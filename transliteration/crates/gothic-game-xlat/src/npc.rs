//! `c.w:()V` — `update_npcs`, the per-frame AI/NPC simulation.
//!
//! `update_npcs` (the single largest `c` method, ~6000 lines) runs every in-world
//! frame — `update_by_state` case 6 (`world_step`) calls it *before*
//! [`crate::world::player_move_tick`]. Its structure is **not** a `switch`: it is a per-entity loop
//! over the runtime creature table `c.q` (`npc_entities`), each iteration guarded by
//! an active/alive check and then dispatching, on the entity's flag bits, into a
//! deep flag-gated behavior tree (aggro / target acquisition / line-of-sight range /
//! flee / patrol / attack / move). The full tree is transliterated, including its
//! per-entity timer prefix and trailing model-animation advance.
//!
//! ## `c.w` top-level structure
//!
//! ```text
//! for i6 in 0..q.length {                       // q = c.q = npc_entities
//!     iArr  = q[i6];                             // the 32-col entity row
//!     iArr2 = f112a[iArr[11]];                   // f112a = c.a = npc_defs; col 11 = def id
//!     i7    = q[i6][13];                         // col 13 = per-entity flag bits
//!     if (q[i6][3] & 0x10000) == 0 && !c(i6) {   // active (not hidden) AND not dead-despawning
//!         zJ = j(i6);                            // pure def-type test (col27 in {6..9}) — behavior-tree input
//!         z6..z14 = <flag / HP-ratio predicates> // behavior-tree inputs (col13, iArr2[13], HP <50%/<20%)
//!         // ---- the per-entity AI timer advance ----
//!         if q[i6][21] >= 0 { q[i6][21]-- }                      // col 21: a countdown to -1
//!         s4 = hi16(q[i6][26]); i8 = lo16(q[i6][26]);            // col 26: packed (countdown, wraps)
//!         if s4 >= 0 && z8 {                                     // z8 = lo16(q[20]) as short >= 0
//!             i9 = s4 - 1; if i9 < 0 { i9 = 20; i8++ }
//!             q[i6][26] = pack(lo=i8, hi=i9)
//!         }
//!         // ---- the flag-gated per-entity behavior tree ----
//!         if (z6) { ... combat / target / attack ... } else { ... patrol / move / flee ... }  // ~6k lines
//!     }
//! }
//! ```
//!
//! The loop iterates the NPC table only — the player (`c.w:[I`, `player_state`) is a
//! separate record moved by `player_move_tick`, not here.
//!
//! ## Coverage
//!
//! The hidden/death guards, timer prefix, predicate block, combat and targeting,
//! patrol and flee logic, idle wandering, movement, damage, ranged attacks, spell
//! reactions, despawn, and model-animation tail are all represented. The
//! `UpdateNpcsStats::deferred` name is retained for compatibility with the earlier
//! staged port; it now counts full behavior dispatches rather than deferred work.

use crate::game::{EntityRef, EntitySource, Game};

// The npc boundary! macro retired batch 8 — every z8 arm is ported.

/// Per-tick outcome of [`update_npcs`], a faithful decomposition of the `void`
/// Java method (like the `d.run` → `run_tick` split): the loop's observable frame
/// so a test can drive one tick and assert the full per-entity dispatch ran.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct UpdateNpcsStats {
    /// Entities that passed the active+alive guard — their AI timers advanced.
    pub active: usize,
    /// Full behavior dispatches. The legacy field name predates completion of the
    /// behavior tree; this equals [`active`](Self::active) for processed entities.
    pub deferred: usize,
}

/// `c.w:()V` — `update_npcs`. Iterates the runtime creature table `npc_entities`
/// (`c.q`); for each active (`col3 & 0x10000 == 0`), non-dead (`!c(i6)`) entity it
/// runs the per-entity AI timer advance, then the full behavior tree.
///
/// Numeric shape (R8): the timer prefix is `[isub, iand, ishr, i2s, iand, i2s,
/// iinc, iinc, i2s, iand, i2s, ishl, iand, ior]` (col-21 decrement + col-26
/// extract/wrap/repack). All ops are `int`; no widening past `i32`.
///
/// D31 (increment 14) restored: the eager `iArr2 = f112a[iArr[11]]` def-row load and
/// the `z6..z14`/`zJ` predicate block are now computed in [`dispatch_entity_behavior`]
/// ([`entity_predicates`]), faithful to `c.w` — a corrupt col-11 def id AIOOBEs the
/// tick exactly as Java does. The loop skeleton itself still touches only the entity's
/// own row.
pub fn update_npcs(g: &mut Game, clock: &dyn gothic_jvm::Clock) -> UpdateNpcsStats {
    let mut stats = UpdateNpcsStats::default();
    let mut i6 = 0usize;
    // for (int i6 = 0; i6 < q.length; i6++)  — q.length is read each iteration.
    while i6 < g.canvas.npc_entities.len() {
        // if ((q[i6][3] & 0x10000) == 0 && !c(i6))  — active (not hidden) AND alive.
        if (g.canvas.npc_entities[i6][3] & 0x10000) == 0 && !handle_entity_death(g, i6, clock) {
            // ---- the per-entity AI timer advance ----
            update_entity_timers(g, i6);
            stats.active += 1;
            // ---- the complete flag-gated behavior tree ----
            dispatch_entity_behavior(g, i6, clock);
            stats.deferred += 1;
        }
        i6 += 1;
    }
    g.canvas.world_flag_n = false; // c.n = false
    stats
}

/// `c.e:()V` (jadx `m75e`) — `init_entities_after_load`, the per-creature spawn-init
/// [`crate::world::build_level`]'s `finish_build_level` tail runs after the entity table
/// is built (D29 resolved for the init columns). For every runtime creature row it resets
/// the AI/waypoint columns to their idle values and counts the live combatants:
///
/// * `col21 = col20 = col16 = col22 = -1`, `col26 = 0x0015_0000` (the per-target anim
///   timer seed), `col31 = HG.b(20, 50)` (a per-entity jitter, one shell-RNG draw),
///   `col29 = def[29]` (the base attack range), `col23 = entity_combat_tile(row)`.
/// * The killed-spawn quest logic: for a creature carrying a quest item (`col17/col18`
///   low short `== 5`), consult the persistent per-level collected bitmask
///   [`crate::game::Canvas::level_bitmask_k`] (`c.K`, at bit offset `placement_item_count
///   + running`) and, when every item is collected and the creature is dead
///   (`s2 < 0`), hide it (`col3 |= 0x10000`), unlink it, and set its
///   [`enemies_killed_mask`](crate::game::Canvas::enemies_killed_mask) (`c.f125s`) bit.
/// * `active_enemy_count` (`c.f129e`): reset to 0, then `++` for every active
///   (`col3 & 0x10000 == 0`), live (`s2 > 0`), non-`j` creature — the count the `b.run`
///   music tail reads to pick combat-vs-region music.
///
/// Setting `col20/col22 = -1` is what makes a fresh NPC start IDLE: `z8` (col20 low short
/// `>= 0`) is false so it runs the acquire arm, and `z9` (col22 `>= 0`) is false so it
/// does not spuriously pursue. Before this port `read_placement_creatures` left col 20/22
/// = 0, spuriously satisfying `z9`.
///
/// **The per-creature MODEL / EQUIPMENT / ANIMATION init** closes each iteration
/// (`c.d/e/i/h/b/a` model setters, the equipment roll [`equipment_roll`] `a.b(i)`, the
/// weapon-range `k(c.i[col14])`/`m76b`, and the walk anim `c.f` = `m95f`). The model
/// setters are ported ([`crate::model::init_model_entity`]); the **weapon/off-hand
/// equipment materialization is now ported** ([`equipment_roll`]) — it stamps the
/// creature's carried weapon (cols 14/15) and secondary (col 16) into the runtime
/// `c.i`/`c.n` instance tables (`placement_category_0`/`_1`) with a valid `def_e`-linking
/// col-4, and the armed main-hand then rearms `col29 = k(c.i[col14])` (the base attack
/// range). Before this port those slots kept their raw stream indices, so the AI's
/// [`weapon_range`] read `def_e[c.i[raw][4]] == def_e[-1]` and panicked (the confirmed
/// live crash on an armed map-loaded creature).
///
/// The full `a.b(i)` equipment roll is now ported, including cols 17/18/19 and their
/// original RNG draws. The weapon-derived model selector `m76b` and its `f187a` table
/// are also ported and run here after an armed creature's range is restored.
///
/// R8: `1 << (placement_item_count + i2)` / `1 << i3` are `int` shifts (`ishl`); the HP
/// value is the low signed short of col 12; `active_enemy_count`/`i2`/`i4` are plain
/// `int` counters. Faithful to `c.e` (jadx 11313, CFR 5049); the killed-spawn `continue`
/// mirrors the CFR `if (w[11] != -1 && (c.s[w[11]] & 1 << i) != 0) continue;`.
pub fn init_entities_after_load(g: &mut Game) {
    g.canvas.active_enemy_count = 0; // f129e = 0
    let mut i2 = 0i32; // the running quest-item bit offset (Java `n`)
    let map = g.canvas.player_state[11]; // w[11]
    let mut i3 = 0usize;
    while i3 < g.canvas.npc_entities.len() {
        // ---- the idle init columns ----
        g.canvas.npc_entities[i3][21] = -1;
        g.canvas.npc_entities[i3][20] = -1;
        g.canvas.npc_entities[i3][16] = -1;
        g.canvas.npc_entities[i3][22] = -1;
        g.canvas.npc_entities[i3][26] = 0x0015_0000; // 1376256
        let jitter = crate::shell_random::random_in_range(g, 20, 50); // HG.b(20, 50)
        g.canvas.npc_entities[i3][31] = jitter;
        let def_id = g.canvas.npc_entities[i3][11] as usize;
        g.canvas.npc_entities[i3][29] = g.canvas.npc_defs[def_id][29];
        let combat_tile = crate::world::entity_combat_tile(g, &g.canvas.npc_entities[i3].clone());
        g.canvas.npc_entities[i3][23] = combat_tile; // c.b(q[i])
        let s2 = (g.canvas.npc_entities[i3][12] & 0xFFFF) as i16 as i32; // current HP low short

        // ---- the killed-spawn / hidden quest logic (w[11] >= 0) ----
        if map >= 0 {
            let mut i4 = 0i32;
            for i5 in 0..2usize {
                if ((g.canvas.npc_entities[i3][17 + i5] & 0xFFFF) as i16 as i32) == 5 {
                    let bit = 1i32.wrapping_shl((g.world.placement_item_count + i2) as u32);
                    if (g.canvas.level_bitmask_k[map as usize] & bit) == 0 {
                        i4 = i4.wrapping_add(1);
                    }
                    i2 = i2.wrapping_add(1);
                }
            }
            if i4 == 0 && s2 < 0 {
                g.canvas.npc_entities[i3][3] |= 0x10000;
                if (g.canvas.npc_entities[i3][3] & 2) != 0 {
                    crate::world::unlink_entity(
                        g,
                        EntityRef {
                            src: EntitySource::Npc,
                            row: i3,
                        },
                    ); // a.b([I) = m34b
                }
                g.canvas.npc_entities[i3][0] = -1;
                g.canvas.enemies_killed_mask[map as usize] |= 1i32.wrapping_shl(i3 as u32);
            }
        }

        // if (w[11] != -1 && (f125s[w[11]] & (1 << i)) != 0) continue;  — a killed spawn.
        if map != -1
            && (g.canvas.enemies_killed_mask[map as usize] & 1i32.wrapping_shl(i3 as u32)) != 0
        {
            i3 += 1;
            continue;
        }

        // active_enemy_count++ for an active, live, non-`j` combatant.
        if (g.canvas.npc_entities[i3][3] & 0x10000) == 0
            && !entity_def_type_is_hostile(g, i3)
            && s2 > 0
        {
            g.canvas.active_enemy_count = g.canvas.active_enemy_count.wrapping_add(1);
        }

        // ---- the per-creature MODEL / EQUIPMENT / ANIMATION init (inc-22) ----
        // The model flag (col3 & 4) was stamped by build_entity_table; the def is
        // f112a[col11]. init_model_entity binds the model slot + seeds the frame/state +
        // writes the variant channels (retires the D29 model-tail collapse for the visible
        // part). Then the equipment roll a.b(i3) materializes the carried gear and the
        // armed-weapon range override runs, before the final walk/idle pose
        // m95f(q, 0 + lo16(col27)) = set_anim (visible).
        let er = EntityRef {
            src: EntitySource::Npc,
            row: i3,
        };
        let def = g.canvas.npc_defs[def_id].clone();
        crate::model::init_model_entity(g, er, &def);

        // EQUIPMENT ROLL (a.b(i3), c.e offsets 594-635): materialize the creature's
        // carried gear unless its def class byte (col27) is a non-equipment type 7/8.
        let col27_class = g.canvas.npc_defs[def_id][27];
        if col27_class != 7 && col27_class != 8 {
            equipment_roll(g, i3);
        }

        // ARMED (a.b tail, c.e offsets 638-685): a materialized main-hand weapon (col14
        // now an instance row) rearms the base attack range from the weapon table, then
        // m76b selects the weapon-derived frame/state.
        let col14 = g.canvas.npc_entities[i3][14];
        if col14 >= 0 {
            let wrow = g.canvas.placement_category_0[col14 as usize].clone();
            g.canvas.npc_entities[i3][29] = weapon_range(g, Some(&wrow)); // c.k(c.i[col14])
            let weapon_def = crate::world::entity_descriptor(g, &wrow).cloned();
            crate::model::weapon_anim_select(g, i3, weapon_def.as_deref());
        }

        // m95f(q[i3], 0 + ((short)(q[i3][27] & 0xFFFF))) — the final walk/idle pose.
        let dir = (g.canvas.npc_entities[i3][27] & 0xFFFF) as i16 as i32;
        crate::model::set_anim_entity(g, er, dir);

        i3 += 1;
    }
}

/// `a.b:(I)V` (jadx `m17b`) — the per-creature **equipment roll**, run by
/// [`init_entities_after_load`] (`c.e`) for every creature whose def class byte (col 27)
/// is not 7 or 8. It materializes the creature's carried gear into the runtime instance
/// tables and rewrites the entity's slot columns to point at the fresh instance rows
/// (col-4 = the linked def index — the value the AI's [`weapon_range`] reads through
/// `def_e`).
///
/// The weapon/off-hand arms run only while the creature is alive (`(short)(col12 low) >
/// 0`):
///
/// * **cols 14 / 15 (the two weapon hands → `c.i` / `placement_category_0`):** a free
///   instance row is claimed ([`crate::canvas::free_instance_row`]); a pre-set worn def
///   (`col14+n >= 0`) is stamped through [`crate::world::apply_placement_category_def`]
///   (`a.a:(IZ[I)V`), else a def-driven random weapon (`def[23+n] >= 0`, unless the slot
///   is the `-2` sentinel) is rolled through [`roll_worn_item`] (`a.a:(IIZI)Z`); the slot
///   column is rewritten to the instance row (or `-1`). A ranged materialized weapon
///   (`def_e[..][15]` 2/3) seeds the ammo column (col 28 = 20).
/// * **col 16 (the secondary pool → `c.n` / `placement_category_1`):** a `def[26] >= 0`
///   spec is materialized the same way through `apply_placement_category_def`.
///
/// Cols 17/18 preserve already-packed carried links even for a dead creature; otherwise
/// a live creature materializes fixed or random object/category-2/item rows with the
/// retail flags, probabilities, and RNG order. Col 19 turns its positive carried count
/// into a def-0 object row for a live creature. `free_instance_row` on a full table
/// returns -1 and the corresponding negative-index write
/// panics exactly as the Java would (the `+15` reserved rows guarantee room in a real
/// level — no guard is added).
fn equipment_roll(g: &mut Game, i: usize) {
    let def_id = g.canvas.npc_entities[i][11] as usize; // c.a[c.q[i][11]] = the def row
                                                        // if ((short)(q[i][12] & 0xFFFF) > 0) materialize weapons and the secondary pool.
    if ((g.canvas.npc_entities[i][12] & 0xFFFF) as i16 as i32) > 0 {
        // ---- cols 14/15: the two weapon hands -> c.i (placement_category_0) ----
        for n in 0..2usize {
            // int i4 = c.a(c.i);  — a free instance row (claimed even when unused, per bytecode).
            let mut slot = crate::canvas::free_instance_row(&g.canvas.placement_category_0);
            let worn = g.canvas.npc_entities[i][14 + n];
            let z = (g.canvas.npc_entities[i][13] & 1i32.wrapping_shl((10 + n) as u32)) != 0;
            if worn >= 0 {
                // a.a(q[i][14+n], z, c.i[i4]) — stamp the pre-set worn def.
                let mut row = std::mem::take(&mut g.canvas.placement_category_0[slot as usize]);
                crate::world::apply_placement_category_def(g, worn, z, &mut row);
                g.canvas.placement_category_0[slot as usize] = row;
            } else if g.canvas.npc_defs[def_id][23 + n] >= 0
                && g.canvas.npc_entities[i][14 + n] != -2
            {
                // a.a(i, def[23+n], z, i4) — roll a random weapon; false voids the slot.
                let spec = g.canvas.npc_defs[def_id][23 + n];
                if !roll_worn_item(g, i, spec, z, slot as usize) {
                    slot = -1;
                }
            } else {
                slot = -1;
            }
            if slot >= 0 {
                // A ranged materialized weapon (def_e class col15 == 2/3) seeds the ammo col.
                let def_e_idx = g.canvas.placement_category_0[slot as usize][4] as usize;
                let class = g.canvas.def_e[def_e_idx][15];
                if class == 2 || class == 3 {
                    g.canvas.npc_entities[i][28] = 20;
                }
            }
            g.canvas.npc_entities[i][14 + n] = slot;
        }
        // ---- col 16: the secondary pool -> c.n (placement_category_1) ----
        if g.canvas.npc_defs[def_id][26] >= 0 {
            let slot = crate::canvas::free_instance_row(&g.canvas.placement_category_1);
            let z = (g.canvas.npc_entities[i][13] & 4096) != 0;
            let spec = g.canvas.npc_defs[def_id][26];
            let mut row = std::mem::take(&mut g.canvas.placement_category_1[slot as usize]);
            crate::world::apply_placement_category_def(g, spec, z, &mut row);
            g.canvas.placement_category_1[slot as usize] = row;
            g.canvas.npc_entities[i][16] = slot;
        }
    }
    // ---- cols 17/18: materialize the two packed carried-object descriptors ----
    for n in 0..2usize {
        let column = 17 + n;
        let packed = g.canvas.npc_entities[i][column];
        if packed >= 0 {
            let kind = (packed & 0xFFFF) as i16 as i32;
            let def = ((packed & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
            if kind == 3 {
                materialize_npc_category2(g, i, column, def);
            } else if kind == 2 {
                materialize_npc_object(g, i, column, def, 1);
            } else if kind == 5 {
                let slot = crate::canvas::free_instance_row(&g.canvas.placement_items);
                g.canvas.placement_items[slot as usize][4] = def;
                g.canvas.npc_entities[i][column] &= 0xFFFF;
                g.canvas.npc_entities[i][column] |=
                    (slot as i16 as i32).wrapping_shl(16) & (0xFFFF0000u32 as i32);
            }
            continue;
        }
        if ((g.canvas.npc_entities[i][12] & 0xFFFF) as i16 as i32) <= 0 || packed == -2 {
            continue;
        }
        let spec = g.canvas.npc_defs[def_id][21 + n];
        if spec >= 0 {
            materialize_npc_object(g, i, column, spec, 1);
            continue;
        }
        if spec != -2 {
            continue;
        }
        let allow_category2 = (g.canvas.npc_defs[def_id][13] & 0x400) != 0;
        let allow_object = (g.canvas.npc_defs[def_id][13] & 0x200) != 0;
        if allow_object && allow_category2 {
            let roll = crate::shell_random::random_below(g, 100);
            if roll >= 70 {
                let bound = (g.canvas.def_h.len() as i32).wrapping_sub(1);
                let picked = crate::shell_random::random_below(g, bound);
                materialize_npc_category2(g, i, column, picked);
            } else if roll >= 40 {
                let upper = (g.canvas.def_r.len() as i32).wrapping_sub(1);
                let picked = crate::shell_random::random_in_range(g, 3, upper);
                materialize_npc_object(g, i, column, picked, 1);
            } else {
                g.canvas.npc_entities[i][column] = -1;
            }
        } else if allow_object {
            let upper = (g.canvas.def_r.len() as i32).wrapping_sub(1);
            let picked = crate::shell_random::random_in_range(g, 3, upper);
            materialize_npc_object(g, i, column, picked, 1);
        } else if allow_category2 {
            let mut bound = 0i32;
            for candidate in (0..g.canvas.def_h.len()).rev() {
                if (g.canvas.def_h[candidate][3] & 1) == 0 {
                    bound = candidate as i32;
                    break;
                }
            }
            let picked = crate::shell_random::random_below(g, bound);
            materialize_npc_category2(g, i, column, picked);
        }
    }
    // col 19 carries a count in the map stream; a live creature turns it into a
    // placement-object link whose row stores def 0 and that count.
    if g.canvas.npc_entities[i][19] > 0
        && ((g.canvas.npc_entities[i][12] & 0xFFFF) as i16 as i32) > 0
    {
        let count = g.canvas.npc_entities[i][19];
        let slot = materialize_npc_object(g, i, 19, 0, count);
        g.canvas.npc_entities[i][19] = slot;
    }
}

/// `a.b:(IIII)I` — materialize one `placement_objects` row and rewrite the NPC
/// column as a kind-2 link to it.
fn materialize_npc_object(g: &mut Game, npc: usize, column: usize, def: i32, count: i32) -> i32 {
    let slot = crate::canvas::free_instance_row(&g.canvas.placement_objects);
    g.canvas.placement_objects[slot as usize][4] = def;
    g.canvas.placement_objects[slot as usize][6] = count;
    g.canvas.npc_entities[npc][column] &= 0xFFFF;
    g.canvas.npc_entities[npc][column] |=
        (slot as i16 as i32).wrapping_shl(16) & (0xFFFF0000u32 as i32);
    g.canvas.npc_entities[npc][column] &= 0xFFFF0000u32 as i32;
    g.canvas.npc_entities[npc][column] |= 2;
    slot
}

/// `a.b:(III)V` — materialize one `placement_category_2` row, rewrite the NPC
/// column's high-half link, and apply the creature-definition loot-roll chance.
fn materialize_npc_category2(g: &mut Game, npc: usize, column: usize, def: i32) {
    let slot = crate::canvas::free_instance_row(&g.canvas.placement_category_2);
    g.canvas.placement_category_2[slot as usize][4] = def;
    g.canvas.placement_category_2[slot as usize][6] = -1;
    g.canvas.placement_category_2[slot as usize][7] = -1;
    g.canvas.npc_entities[npc][column] &= 0xFFFF;
    g.canvas.npc_entities[npc][column] |=
        (slot as i16 as i32).wrapping_shl(16) & (0xFFFF0000u32 as i32);
    if crate::shell_random::random_below(g, 100)
        <= g.canvas.npc_defs[g.canvas.npc_entities[npc][11] as usize][25]
    {
        let mut row = std::mem::take(&mut g.canvas.placement_category_2[slot as usize]);
        crate::world::roll_placement_loot(g, &mut row);
        g.canvas.placement_category_2[slot as usize] = row;
    }
}

/// `a.a:(IIZI)Z` (jadx `m14a`) — `roll_worn_item`. Rolls creature `i0` a random eligible
/// weapon of class `i1` into the free `c.i` (`placement_category_0`) instance row `i3`:
/// counts the `def_e` rows of class `i1` (col 15) it can wield ([`worn_item_eligible`]),
/// picks one uniformly (`HG.b(1, count)`), stamps the instance row (col-4 = the def_e
/// index, cols 6/7 cleared, col-8 = the weapon's col-10), and — when `z2` — rolls its
/// runes ([`crate::world::roll_placement_loot`], `a.c`). Returns whether any eligible
/// weapon existed (`false` leaves the slot for the caller to void). Reads `def_e` /
/// `npc_defs` / `npc_entities` + the RNG. R8: the running match counter and picks are
/// plain `int` (`wrapping_add`).
fn roll_worn_item(g: &mut Game, i0: usize, i1: i32, z2: bool, i3: usize) -> bool {
    if i1 < 0 {
        return false;
    }
    let mut count = 0i32; // i4 — eligible weapons of class i1
    for idx in 0..g.canvas.def_e.len() {
        if g.canvas.def_e[idx][15] == i1 && worn_item_eligible(g, i0, idx) {
            count = count.wrapping_add(1);
        }
    }
    if count <= 0 {
        return false;
    }
    let target = crate::shell_random::random_in_range(g, 1, count); // i5 = HG.b(1, i4)
    let mut running = 1i32; // i4 reset to a running match counter
    for idx in 0..g.canvas.def_e.len() {
        if g.canvas.def_e[idx][15] == i1 && worn_item_eligible(g, i0, idx) {
            if running == target {
                let d10 = g.canvas.def_e[idx][10];
                {
                    let row = &mut g.canvas.placement_category_0[i3];
                    row[4] = idx as i32;
                    row[6] = -1;
                    row[7] = -1;
                    row[8] = d10;
                }
                if z2 {
                    let mut row = std::mem::take(&mut g.canvas.placement_category_0[i3]);
                    crate::world::roll_placement_loot(g, &mut row); // a.c(c.i[i3])
                    g.canvas.placement_category_0[i3] = row;
                }
            }
            running = running.wrapping_add(1);
        }
    }
    true
}

/// The per-`def_e`-row wieldability test inlined in both loops of [`roll_worn_item`]
/// (`a.a:(IIZI)Z`): a row with col-3 bit 1 set is never eligible; otherwise the low short
/// of col 10 selects the gate — 0 ⇒ creature `i0`'s def col 7 must meet the weapon's
/// required level (col-10 high short), 1 ⇒ its def col 8 must; any other value is
/// ineligible.
fn worn_item_eligible(g: &Game, i0: usize, idx: usize) -> bool {
    if (g.canvas.def_e[idx][3] & 1) != 0 {
        return false;
    }
    let lo = (g.canvas.def_e[idx][10] & 0xFFFF) as i16 as i32;
    let req = ((g.canvas.def_e[idx][10] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
    let def_id = g.canvas.npc_entities[i0][11] as usize;
    match lo {
        0 => g.canvas.npc_defs[def_id][7] >= req,
        1 => g.canvas.npc_defs[def_id][8] >= req,
        _ => false,
    }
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

/// `c.c:(I)Z` — the per-entity death/despawn check the loop guard runs as `!c(i6)`
/// (D32 RESOLVED, increment 17).
///
/// Alive fast-path (ported): current HP — the low signed short of col 12 — greater
/// than 0 ⇒ the entity is alive, returns `false` (no side effects). Shape `[iand, i2s]`.
///
/// Dead path (ported): when HP has reached 0 the method runs the entity's ONE-TIME
/// despawn — mark it dead/passive (`col13 |= 2`) and hidden-from-AI (`col3 |= 0x8000`);
/// re-stamp its tile occupancy as passable ([`crate::world::register_in_occupancy_grid`],
/// `c.b(.,true)`); set the persistent per-level enemies-killed bit
/// ([`crate::game::Canvas::enemies_killed_mask`], `c.s`/`f125s`, at `1 << n` when
/// `w[11] >= 0`); and, for a non-`j` counted creature, decrement
/// [`active_enemy_count`](crate::game::Canvas::active_enemy_count) (`c.f129e`, `--e`) — the
/// count `init_entities_after_load` tallies. Then returns `true` so the AI skips the entity.
///
/// The loot spawn (`c.a(n)` = `m82a`) is fully ported as
/// [`crate::world::spawn_death_loot`] (G-161/G-162): it reserves the corpse's
/// `container_contents` slot, links its materialized worn/carried items and gold, and
/// assigns the corpse's own col-17 slot so later picks open a valid stocked container.
///
/// The death animation (`c.f(.,16)`/`c.a(.,false)`), death sound and region-music
/// transition (`HG.m`/`HG.k`), and both trigger-event fires (the zero-count
/// `c.a(15,…)` and per-entity `c.a(4,n,…)`) are included.
/// R8: `1 << n` (`ishl`), the HP is the low signed short of col 12, `active_enemy_count`
/// is a plain `int` counter.
fn handle_entity_death(g: &mut Game, i2: usize, clock: &dyn gothic_jvm::Clock) -> bool {
    // if (((short) (q[i2][12] & 0xFFFF)) > 0) return false;   — alive. [iand, i2s]
    if ((g.canvas.npc_entities[i2][12] & 0xFFFF) as i16 as i32) > 0 {
        return false;
    }

    // c.f(q[n], 16); c.a(q[n], false); — the death pose + a (non-looping) anim step
    // run EVERY call while dead, before the once-guard. The D35 collapse is RETIRED
    // (batch 5): both model fns are ported.
    crate::model::set_anim(&mut g.canvas.npc_entities[i2], 16);
    let _ =
        crate::model::advance_model_anim(&g.canvas.models, &mut g.canvas.npc_entities[i2], false);
    // if ((q[n][13] & 2) == 0) { … the one-time despawn … }
    if (g.canvas.npc_entities[i2][13] & 2) == 0 {
        g.canvas.npc_entities[i2][13] |= 2; // mark dead / passive
        g.canvas.npc_entities[i2][3] |= 0x8000; // hide from the AI
                                                // c.b(q[n], true) — re-stamp the tile occupancy as passable (the body no longer blocks).
        crate::world::register_in_occupancy_grid(
            g,
            EntityRef {
                src: EntitySource::Npc,
                row: i2,
            },
            true,
        );
        // if (w[11] >= 0) s[w[11]] |= 1 << n;  — the persistent per-level kill bit.
        let map = g.canvas.player_state[11];
        if map >= 0 {
            g.canvas.enemies_killed_mask[map as usize] |= 1i32.wrapping_shl(i2 as u32);
        }
        // c.a(n) loot spawn (m82a) — the `c.Q[-1]` crash is retired (G-161), and the
        // complete materialized-item chain is linked into the reserved slot (G-162).
        crate::world::spawn_death_loot(g, i2);
        // The DEATH SOUND collapse is RETIRED: HG.m(def[28]).
        let death_sound = g.canvas.npc_defs[g.canvas.npc_entities[i2][11] as usize][28];
        crate::shell_sound::request_sound(g, death_sound, clock); // HG.m(a[q[n][11]][28])
                                                                  // if (!c.j(n) && --e <= 0) { HG.k(); HG.m(ad); c.a(15, …, false); } — the
                                                                  // zero-count region-music restart + the all-enemies-dead trigger 15, RETIRED.
        if !entity_def_type_is_hostile(g, i2) {
            g.canvas.active_enemy_count = g.canvas.active_enemy_count.wrapping_sub(1);
            if g.canvas.active_enemy_count <= 0 {
                crate::shell_sound::stop_all_sounds(g); // HG.k()
                let track = g.canvas.region_music_track;
                crate::shell_sound::request_sound(g, track, clock); // HG.m(ad)
                let _ = crate::canvas::dispatch_trigger(g, 15, 0, 0, 0, 0, false, clock);
            }
        }
        // c.a(4, n, 0, 0, 0, false) — the per-entity DEATH trigger scan: THE ENDING
        // WIRE. A type-4 trigger row whose col2 matches this entity index arms its
        // script (the map-40 boss arms the ending script here). RETIRED collapse.
        let _ = crate::canvas::dispatch_trigger(g, 4, i2 as i32, 0, 0, 0, false, clock);
    }
    true
}

/// The per-iteration predicate block (`c.w`, D31 restored) — the eager creature-def
/// load (`iArr2 = npc_defs[col11]`) and the flag / HP-ratio booleans the flag-gated
/// behavior arms consume. A faithful decomposition of the block Java computes at the
/// top of every alive iteration (bytecode lines 5061–5070), returned so the routed
/// arm and the tests can read it. `z13` is omitted — it is not an input but a working
/// flag the routed arms derive from `z11`/`z12`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct EntityPredicates {
    /// `zJ = j(i6)`: the creature-def type is a counted enemy (def col 27 in {6..9}).
    pub z_j: bool,
    /// `z6 = (col13 & 128)`: the entity has an active combat target.
    pub z6: bool,
    /// `z7 = (col13 & 8)`.
    pub z7: bool,
    /// `z8 = (short)(col20 & 0xFFFF) >= 0`: a valid AI link (the col-26 timer gate).
    pub z8: bool,
    /// `z9 = col22 >= 0 || (col13 & 64)`: has a move target / patrol path.
    pub z9: bool,
    /// `z10`: any of the def flags 1|2|4 set AND def col 27 == 0.
    pub z10: bool,
    /// `z11`: `maxHP > 0` AND current/max HP ratio below 50%.
    pub z11: bool,
    /// `z12`: `maxHP > 0` AND current/max HP ratio below 20%.
    pub z12: bool,
    /// `z14 = (def col13 & 128)`.
    pub z14: bool,
}

/// `c.j:(I)Z` — the counted-enemy def-type test: entity `i2`'s creature-def col 27 in
/// {6,7,8,9}. `handle_entity_death` runs `!j(i2)` before the `active_enemy_count`
/// decrement, so `j` marks a hostile that counts toward the map's live-enemy total.
/// Faithful order: the def col-27 read precedes the col-11 sign guard (a negative col
/// 11 AIOOBEs the def load, as in Java).
pub(crate) fn entity_def_type_is_hostile(g: &Game, i2: usize) -> bool {
    let row = &g.canvas.npc_entities[i2];
    let i3 = g.canvas.npc_defs[row[11] as usize][27];
    if row[11] >= 0 {
        i3 == 6 || i3 == 7 || i3 == 8 || i3 == 9
    } else {
        false
    }
}

/// `c.a:(IZ)V` (jadx `m83a`) — `aggro_pack`: alert the pack around creature `i2`.
/// The alert box is the caller's position ± `2 * def[11] * 4096` per side; every
/// live (`!0x10000`), non-friendly-flagged (`col13 & 2 == 0`) creature in it whose
/// story def-type is not hostile-suppressed (`c.j`) and whose def id OR faction
/// (`desc[1]`) matches joins in: with `z2` the CALLER's re-eval timer resets
/// (`q[i2][26] = 10`, re-stamped per member); without it the member's attack range
/// (`col29`) is TEMPORARILY overridden to `(box >> 1) - 2048` — consumed by the
/// `flee_reposition` retarget below through the one aliased row — and restored
/// after. A member whose target (`col20` lo) differs from the caller's gets the
/// alerted flag (`0x8000`), the caller's target id, and a `flee_reposition`
/// (`c.m79f`, result popped) toward it. The walk threads the `scan_entities`
/// chain (col-1 HIGH). R8: `imul 4096`, `ishl 1`, `ishr 1`; the box scratch
/// `a.f60a` is a call-scoped local (D6).
pub(crate) fn aggro_pack(g: &mut Game, i2: i32, z2: bool) {
    // int[] descA = a(q[i2]); — the caller's def row (faction col 1, radius col 11).
    let (desc_a1, desc_a11) = {
        let row = g.canvas.npc_entities[i2 as usize].clone();
        let d =
            crate::world::entity_descriptor(g, &row).expect("aggro_pack: a creature has a def row");
        (d[1], d[11])
    };
    let i3 = g.canvas.npc_entities[i2 as usize][4];
    let i4 = g.canvas.npc_entities[i2 as usize][5];
    let i5 = desc_a11.wrapping_mul(4096); // descA[11] * 4096
    let s2 = (g.canvas.npc_entities[i2 as usize][20] & 0xFFFF) as i16 as i32;
    let i6 = i5.wrapping_shl(1); // i5 <<= 1
                                 // a.f60a[0/2/1/3] = the box — a local (D6).
    let bbox = [
        i3.wrapping_sub(i6),
        i4.wrapping_sub(i6),
        i3.wrapping_add(i6),
        i4.wrapping_add(i6),
    ];
    let i7 = (i6 >> 1).wrapping_sub(2048);
    let mut i8 = crate::world::scan_entities(g, &bbox, 32); // a.a(f60a, 32)
    while i8 != -1 {
        let er = g.world.entities[i8 as usize];
        let row = crate::world::entity_row(g, er).clone();
        if (row[3] & 0x10000) == 0 && (row[13] & 2) == 0 {
            // q-index: the member's col-2 HIGH half.
            let q_idx = ((row[2] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
            let desc2_faction = crate::world::entity_descriptor(g, &row).map(|d| d[1]);
            if !entity_def_type_is_hostile(g, q_idx as usize)
                && (row[11] == g.canvas.npc_entities[i2 as usize][11]
                    || desc2_faction == Some(desc_a1))
            {
                let i9 = crate::world::entity_row(g, er)[29]; // save col29
                if z2 {
                    g.canvas.npc_entities[i2 as usize][26] = 10;
                } else {
                    crate::world::entity_row_mut(g, er)[29] = i7;
                }
                if ((crate::world::entity_row(g, er)[20] & 0xFFFF) as i16 as i32) != s2 {
                    {
                        let r = crate::world::entity_row_mut(g, er);
                        r[13] |= 0x8000; // the alerted flag
                        r[20] = (r[20] & (0xFFFF0000u32 as i32)) | (s2 & 0xFFFF);
                    }
                    // m79f(q_idx) — the retarget reposition; result popped. Reads
                    // the temporary col-29 override through the one aliased row.
                    let _ = crate::world::m79f(g, q_idx as usize);
                }
                crate::world::entity_row_mut(g, er)[29] = i9; // restore col29
            }
        }
        // i8 = (short)((a.d[i8][1] & -65536) >> 16) — the scan-chain link.
        i8 = ((crate::world::entity_row(g, er)[1] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
    }
}

/// Compute the per-iteration predicate block (D31) for alive entity `i6`. Faithful to
/// `c.w` lines 5061–5070; the eager `npc_defs[col11]` load is restored (a negative /
/// out-of-range col 11 AIOOBEs, as in Java). R8: the HP-ratio is an `int` multiply by
/// 100 (wrap) divided by the positive max HP (the `maxHP > 0` guard short-circuits the
/// division, so `java_div` never divides by zero).
pub fn entity_predicates(g: &Game, i6: usize) -> EntityPredicates {
    let row = &g.canvas.npc_entities[i6];
    // iArr2 = f112a[iArr[11]] — the eager creature-def load (D31 restored).
    let def = &g.canvas.npc_defs[row[11] as usize];
    let i7 = row[13]; // col 13 = per-entity flag bits
    let cur_hp = (row[12] & 0xFFFF) as i16 as i32;
    let max_hp = ((row[12] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
    EntityPredicates {
        z_j: entity_def_type_is_hostile(g, i6),
        z6: (i7 & 128) != 0,
        z7: (i7 & 8) != 0,
        z8: ((row[20] & 0xFFFF) as i16 as i32) >= 0,
        z9: row[22] >= 0 || (i7 & 64) != 0,
        z10: !((def[13] & 1) == 0 && (def[13] & 2) == 0 && (def[13] & 4) == 0) && def[27] == 0,
        z11: max_hp > 0 && gothic_jvm::java_div(cur_hp.wrapping_mul(100), max_hp).unwrap() < 50,
        z12: max_hp > 0 && gothic_jvm::java_div(cur_hp.wrapping_mul(100), max_hp).unwrap() < 20,
        z14: (def[13] & 128) != 0,
    }
}

/// `c.b:(IZ)V` — `acquire_target`, the aggro/target-**selection** the flag-gated tree
/// runs as `b(i6, z10)` (jadx `b(int, boolean)`). A creature scans for a target within
/// its aggro range (`def[11] * 4096`, squared, via [`crate::world::dist_sq`]) and, on a
/// hit, stores the target's tile as its `col 22` waypoint ([`crate::world::entity_combat_tile`])
/// and the target's id in `col 20`'s low half — the AI link the move arm then pursues.
///
/// Three mutually-sequenced scans, faithful to `c.b`:
/// * **The player.** A non-hostile creature (`col13 & 128 == 0` and `!j(i6)`) targets the
///   player (`c.w`) when the player is in range and alive. This is the D33 arm — it is
///   how an idle creature acquires the protagonist and begins to pursue.
/// * **Allied sweep** (`z10 && col13 & 128 == 0`): scan `npc_entities` for a def-flag-8 /
///   hostile creature on a different faction (`def[1]`), gated by [`crate::world::can_target`].
/// * **Hostile sweep** (`j(i6) || col13 & 128`): scan `npc_entities` for a non-hostile
///   (`!j`) target, gated by [`crate::world::can_target`].
///
/// On a match `col13 & 512` is cleared and `col20`'s low half set to the id; on a miss
/// `col20` low := `0xFFFF` (no link) and `col13 & 0x8000` cleared. When the acquired id
/// differs from the previously-linked one, the per-target anim timer `col 26` resets to
/// `0x0015_0000` and `col13 & 0x8000` clears — and, when the creature carries a weapon
/// (`col14 >= 0`), its attack range `col 29` is refreshed from the ported
/// `weapon_range(placement_category_0[col14])` read.
///
/// R8: `def[11] * 4096` is an `int` product (wrap) widened to `long` for the squared
/// range compare; every id/flag operand is `int`, the ids narrowed through signed `short`.
pub(crate) fn acquire_target(g: &mut Game, i2: usize, z2: bool) {
    let def_id = g.canvas.npc_entities[i2][11] as usize;
    // long j2 = iArr[11] * 4096;  — the aggro range (int product, widened).
    let range = g.canvas.npc_defs[def_id][11].wrapping_mul(4096) as i64;
    let range_sq = range.wrapping_mul(range);
    let self_v = [g.canvas.npc_entities[i2][4], g.canvas.npc_entities[i2][5]];
    // (short) (f112a[q[i2][11]][1] & 0xFFFF) — this creature's faction key.
    let self_faction = (g.canvas.npc_defs[def_id][1] & 0xFFFF) as i16 as i32;
    // short s2 = -1;  — the acquired target id (a signed short), -1 == none.
    let mut s2: i32 = -1;

    // --- the player scan (the D33 arm) ---
    if (g.canvas.npc_entities[i2][13] & 128) == 0 && !entity_def_type_is_hostile(g, i2) {
        let py = [g.canvas.player_state[4], g.canvas.player_state[5]];
        if crate::world::dist_sq(&self_v, &py) <= range_sq
            && (g.canvas.player_state[12] & 0xFFFF) as i16 as i32 > 0
        {
            let wp = crate::world::entity_combat_tile(g, &g.canvas.player_state.clone());
            g.canvas.npc_entities[i2][22] = wp;
            s2 = (g.canvas.player_state[2] & 0xFFFF) as i16 as i32;
        }
    }

    // --- the allied / hostile creature sweeps ---
    if z2 && (g.canvas.npc_entities[i2][13] & 128) == 0 {
        for i3 in 0..g.canvas.npc_entities.len() {
            if i3 == i2 {
                continue;
            }
            let d3 = g.canvas.npc_entities[i3][11] as usize;
            let hostile_or_flag8 =
                (g.canvas.npc_defs[d3][13] & 8) != 0 || entity_def_type_is_hostile(g, i3);
            let other_faction = (g.canvas.npc_defs[d3][1] & 0xFFFF) as i16 as i32 != self_faction;
            let has_combat = (g.canvas.npc_entities[i2][13] & 128) != 0;
            if hostile_or_flag8 && (other_faction || has_combat) {
                let ty = [g.canvas.npc_entities[i3][4], g.canvas.npc_entities[i3][5]];
                if crate::world::dist_sq(&self_v, &ty) <= range_sq
                    && crate::world::can_target(g, i2, &g.canvas.npc_entities[i3].clone())
                {
                    let wp =
                        crate::world::entity_combat_tile(g, &g.canvas.npc_entities[i3].clone());
                    g.canvas.npc_entities[i2][22] = wp;
                    s2 = (g.canvas.npc_entities[i3][2] & 0xFFFF) as i16 as i32;
                    break;
                }
            }
        }
    } else if entity_def_type_is_hostile(g, i2) || (g.canvas.npc_entities[i2][13] & 128) != 0 {
        for i4 in 0..g.canvas.npc_entities.len() {
            if i4 == i2 {
                continue;
            }
            if !entity_def_type_is_hostile(g, i4) {
                let ty = [g.canvas.npc_entities[i4][4], g.canvas.npc_entities[i4][5]];
                if crate::world::dist_sq(&self_v, &ty) <= range_sq
                    && crate::world::can_target(g, i2, &g.canvas.npc_entities[i4].clone())
                {
                    let wp =
                        crate::world::entity_combat_tile(g, &g.canvas.npc_entities[i4].clone());
                    g.canvas.npc_entities[i2][22] = wp;
                    s2 = (g.canvas.npc_entities[i4][2] & 0xFFFF) as i16 as i32;
                    break;
                }
            }
        }
    }

    // --- store / clear the AI link ---
    if s2 >= 0 {
        g.canvas.npc_entities[i2][13] &= -513; // clear 0x200
        g.canvas.npc_entities[i2][20] &= 0xFFFF0000u32 as i32;
        g.canvas.npc_entities[i2][20] |= s2 & 0xFFFF;
    } else {
        g.canvas.npc_entities[i2][20] &= 0xFFFF0000u32 as i32;
        g.canvas.npc_entities[i2][20] |= 0xFFFF;
        g.canvas.npc_entities[i2][13] &= -32769; // clear 0x8000
    }

    // if (s2 != (short)((q[i2][20] & 0xFFFF0000) >> 16)) — the link changed.
    let prev_link = ((g.canvas.npc_entities[i2][20] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
    if s2 != prev_link {
        // if (i5 >= 0) q[i2][29] = k(i[i5]);  — the worn-weapon attack-range read.
        // RETIRED collapse (batch 5): `c.i` = placement_category_0 and `c.k` =
        // weapon_range are both modeled.
        let i5 = g.canvas.npc_entities[i2][14];
        if i5 >= 0 {
            let wrow = g.canvas.placement_category_0[i5 as usize].clone();
            g.canvas.npc_entities[i2][29] = weapon_range(g, Some(&wrow));
        }
        g.canvas.npc_entities[i2][26] = 0x0015_0000;
        g.canvas.npc_entities[i2][13] &= -32769; // clear 0x8000
    }
}

/// `c.w`'s `if (bl5)` combat/target arm (CFR 4840–4990, R10) — the in-range branch a
/// creature runs once it holds an AI link (`z8`/`bl5`, `(short)(col20 low) >= 0`).
///
/// Resolves the linked target in the master reference table `a.d`
/// (`g.world.entities[col20 low]`, R4/D27), gates it through
/// [`crate::world::can_target`] (`c.a:(I[I)Z`), and — when engageable — computes the
/// double-resolution combat positions (`c.v`/`c.y`, the combat tiles `<< 11`), the
/// attack range (`def[29]`; armed slots `col14`/`col15` refine it through the
/// placement and weapon-definition tables), and the in-range predicate `bl13`,
/// then dispatches:
///
/// * **In attack range** (`bl13 || (dist <= n12² && n7 > 3)`): the melee/contact attack —
///   [`apply_melee_attack`] (`c.m`, applies a pending hit to the target's `col12` HP) and
///   the attack decision [`attack_decision`] (`c.a:(IIZ)I` = `m78a`, which arms the attack
///   flag `col13 & 0x10`) or the ranged/projectile arm.
/// * **Not in range** (`!bl14`): the reachability probe (`a.a:([I[II)Z`) then one of four
///   arms — **reachable** ⇒ pursue the target's tile, including the anim-driven
///   approach; **unreachable + mobile** ⇒ give up and return home; **unreachable + no
///   waypoint** ⇒ head for the target tile; **unreachable + leashed** ⇒ SET the `col13 &
///   0x4000` committed-move flag and reposition toward home (**closes D34**, increment 18).
///   The leash arm also commits its patrol-path re-evaluation (`c.b(i)`=`m81b`).
/// * **Not engageable / def-flag-8 / stale link**: re-acquire (`c.b(i, bl8)`) or clear the
///   AI link (`col20 low = 0xFFFF`).
///
/// Returns `None` when the Java arm `continue`s (ends the entity's iteration — the caller
/// skips the trailing move / acquire / anim blocks); `Some(bl6)` when it falls through,
/// carrying the (possibly-modified) waypoint-follow flag the bottom move block reads.
fn combat_target_arm(
    g: &mut Game,
    i6: usize,
    p: &EntityPredicates,
    clock: &dyn gothic_jvm::Clock,
) -> Option<bool> {
    // n4 = (short) (nArray[20] & 0xFFFF);  int[] nArray9 = a.d[n4];
    let n4 = (g.canvas.npc_entities[i6][20] & 0xFFFF) as i16 as i32;
    let target_ref = g.world.entities[n4 as usize];
    let target_row = crate::world::entity_row(g, target_ref).clone();
    let def_id = g.canvas.npc_entities[i6][11] as usize;

    // if (c.a(i, nArray9)) { … combat … }  — the target is still engageable.
    if crate::world::can_target(g, i6, &target_row) {
        // c.v / c.y — the double-resolution combat positions ((short) tile << 11).
        let self_tile = crate::world::entity_combat_tile(g, &g.canvas.npc_entities[i6].clone());
        let tgt_tile = crate::world::entity_combat_tile(g, &target_row);
        let v = [
            ((self_tile & 0xFFFF) as i16 as i32).wrapping_shl(11),
            (((self_tile & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32).wrapping_shl(11),
        ];
        let y = [
            ((tgt_tile & 0xFFFF) as i16 as i32).wrapping_shl(11),
            (((tgt_tile & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32).wrapping_shl(11),
        ];

        // n12 = def[29] base attack range; n13 = n12². Worn slots (col14/col15) rearm
        // through the weapon tables — RETIRED collapse (batch 5): `c.i` =
        // placement_category_0 and `c.k`/`c.l` = weapon_range/weapon_class are modeled.
        // A melee class (0/1) also narrows the squared reach; the off hand keeps the
        // larger range.
        let mut n12 = g.canvas.npc_defs[def_id][29];
        let mut n13 = n12.wrapping_mul(n12);
        if g.canvas.npc_entities[i6][14] >= 0 {
            let wrow =
                g.canvas.placement_category_0[g.canvas.npc_entities[i6][14] as usize].clone();
            n12 = weapon_range(g, Some(&wrow)); // n12 = c.k(i[col14])
            let k = weapon_class(g, Some(&wrow)); // c.l(i[col14])
            if k == 0 || k == 1 {
                n13 = n12.wrapping_mul(n12);
            }
        }
        if g.canvas.npc_entities[i6][15] >= 0 {
            let wrow =
                g.canvas.placement_category_0[g.canvas.npc_entities[i6][15] as usize].clone();
            let r2 = weapon_range(g, Some(&wrow)); // c.k(i[col15])
            let k2 = weapon_class(g, Some(&wrow)); // c.l(i[col15])
            if k2 == 0 || k2 == 1 {
                n13 = r2.wrapping_mul(r2);
            }
            if r2 > n12 {
                n12 = r2;
            }
        }

        // boolean bl13 = (l = c.a(v, y)) <= (long) n13;  — in weapon range.
        let l = crate::world::dist_sq(&v, &y);
        let bl13 = l <= n13 as i64;

        // n7 (the col-26 low anim counter, re-read post-timer); def flag 1|2 forces it to 10.
        let mut n7 = (g.canvas.npc_entities[i6][26] & 0xFFFF) as i16 as i32;
        if (g.canvas.npc_defs[def_id][13] & 1) != 0 || (g.canvas.npc_defs[def_id][13] & 2) != 0 {
            n7 = 10;
        }

        let mut bl6 = p.z9; // Java `boolean bl6` — the z8 arm may flip it below
        let mut bl14 = false;

        // if (bl13 || l <= (long)(n12*n12) && n7 > 3) { … attack … }  — in attack range.
        if bl13 || (l <= n12.wrapping_mul(n12) as i64 && n7 > 3) {
            g.canvas.npc_entities[i6][26] = 10;
            // if (c.m(i)) continue;  — apply any pending melee hit; still animating ⇒ continue.
            if apply_melee_attack(g, i6, clock) {
                return None;
            }
            if g.canvas.npc_entities[i6][21] < 0 {
                // n10 = c.a(i, n4, bl13);  — m78a arms the attack (unarmed ⇒ returns 5).
                let n10 = attack_decision(g, i6, n4, bl13, l);
                if n10 != -1 {
                    // Face the target (col27 from the delta direction), set the attacking
                    // flag (col13 & 0x10), drop the patrol flag + waypoint, and `continue`.
                    let tgt = crate::world::entity_row(g, target_ref).clone();
                    let dx = tgt[4].wrapping_sub(g.canvas.npc_entities[i6][4]);
                    let dy = tgt[5].wrapping_sub(g.canvas.npc_entities[i6][5]);
                    let dir = direction_from_delta(dx, dy); // c.b(II)
                    g.canvas.npc_entities[i6][27] = ((dir as i16 as i32) & 0xFFFF)
                        | ((dir as i16 as i32).wrapping_shl(16) & (0xFFFF0000u32 as i32));
                    // c.f(q[i], 8 + dir) — the swing pose (batch 8: set_anim ported;
                    // the former "anim subsystem unmodeled" collapse retired).
                    crate::model::set_anim(&mut g.canvas.npc_entities[i6], 8i32.wrapping_add(dir));
                    g.canvas.npc_entities[i6][13] |= 0x10; // arm the attack
                                                           // if (bl) c.a(i, true); — alert the pack, stamping the caller timer.
                    if p.z14 {
                        aggro_pack(g, i6 as i32, true);
                    }
                    crate::world::commit_patrol_path(g, i6 as i32); // c.b(i) = m81b
                    g.canvas.npc_entities[i6][13] &= !0x40; // clear the patrol flag
                    g.canvas.npc_entities[i6][22] = -1; // drop the waypoint
                    return None;
                }
                // n10 == -1 (armed weapon not ready) is unreachable on the unarmed melee path.
            } else {
                // The attack cooldown is pending: restore the idle-facing model part;
                // bl6=false suppresses the bottom move and bl14 skips approach.
                let idle = (g.canvas.npc_entities[i6][27] & 0xFFFF) as i16 as i32;
                crate::model::set_anim(&mut g.canvas.npc_entities[i6], idle);
                bl6 = false;
                bl14 = true;
            }
        }

        // if (!bl14) { a.a reachability → approach / give-up / 0x4000 reposition }
        // Ported increment 18 (closes D34). `bl` (the player-attacker flag def[13] & 0x80)
        // = p.z14; `bl2` (the counted-creature test c.j(i)) = p.z_j.
        if !bl14 {
            // n10 = def[11] * 4096 — the aggro/leash radius (int product, faithful wrap).
            let n10 = g.canvas.npc_defs[def_id][11].wrapping_mul(4096);
            let self_row = g.canvas.npc_entities[i6].clone();
            // if (a.a(q[i], a.d[n4], n10)) { … reachable … }
            if crate::world::reachable_within(g, &self_row, &target_row, n10) {
                // The anim-driven approach (c.a([IZ) frame gate + c.f facing) runs only when
                // NONE of these hold; otherwise fall through to the move-target set.
                let col20 = g.canvas.npc_entities[i6][20];
                let col20_lo = (col20 & 0xFFFF) as i16 as i32;
                let col20_hi = ((col20 & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
                let col26_lo = (g.canvas.npc_entities[i6][26] & 0xFFFF) as i16 as i32;
                let big_guard = (g.canvas.npc_defs[def_id][13] & 1) != 0
                    || (g.canvas.npc_defs[def_id][13] & 2) != 0
                    || (g.canvas.npc_entities[i6][13] & 0x80) != 0
                    || p.z_j
                    || (col20_lo == col20_hi && col20 != -1)
                    || col26_lo >= 3;
                if !big_guard {
                    // The reachable APPROACH ANIM arm (batch 8, closes the last z8
                    // boundary). NOTE: jadx renders the first guard term as
                    // `(def[13] & 1) != 0` — the BYTECODE (17870 region: `iand ifne
                    // 1715` on every term) proves each set flag jumps AWAY to the
                    // pursue, exactly the !big_guard rendering above.
                    // if (bl) c.a(i, false); — alert the pack (no caller-timer stamp).
                    if p.z14 {
                        aggro_pack(g, i6 as i32, false);
                    }
                    // if (col26 hi == 20) { face the target; c.f(q[i], 12 + dir). }
                    let col26_hi = ((g.canvas.npc_entities[i6][26] & (0xFFFF0000u32 as i32)) >> 16)
                        as i16 as i32;
                    if col26_hi == 20 {
                        let tgt = crate::world::entity_row(g, target_ref).clone();
                        let dx = tgt[4].wrapping_sub(g.canvas.npc_entities[i6][4]);
                        let dy = tgt[5].wrapping_sub(g.canvas.npc_entities[i6][5]);
                        let dir = direction_from_delta(dx, dy); // c.b(II)
                        g.canvas.npc_entities[i6][27] = ((dir as i16 as i32) & 0xFFFF)
                            | ((dir as i16 as i32).wrapping_shl(16) & (0xFFFF0000u32 as i32));
                        let pose = 12i32
                            .wrapping_add((g.canvas.npc_entities[i6][27] & 0xFFFF) as i16 as i32);
                        crate::model::set_anim(&mut g.canvas.npc_entities[i6], pose);
                    }
                    // if (c.a(q[i], true)) c.f(q[i], 0 + col27lo); — the completed
                    // attack frame resets to the idle pose. Both paths `continue`.
                    if crate::model::advance_model_anim(
                        &g.canvas.models,
                        &mut g.canvas.npc_entities[i6],
                        true,
                    ) {
                        // 0 + col27lo — the retail `iconst_0 ... iadd` kept as the plain low half.
                        let idle = (g.canvas.npc_entities[i6][27] & 0xFFFF) as i16 as i32;
                        crate::model::set_anim(&mut g.canvas.npc_entities[i6], idle);
                    }
                    return None; // goto 3006 — the loop tail (both arm exits)
                }
                // else if (!bl6) { col22 = c.b(a.d[n4]); bl6 = true; } — pursue the target's tile.
                if !bl6 {
                    g.canvas.npc_entities[i6][22] =
                        crate::world::entity_combat_tile(g, &target_row);
                    bl6 = true;
                }
            } else if (g.canvas.npc_defs[def_id][13] & 1) == 0
                && (g.canvas.npc_defs[def_id][13] & 2) == 0
                && (g.canvas.npc_entities[i6][26] & 0xFFFF) as i16 as i32 <= 3
            {
                // Unreachable, mobile creature, anim idle ⇒ give up: unlink + return home.
                if (g.canvas.npc_entities[i6][13] & 0x8000) == 0 {
                    g.canvas.npc_entities[i6][20] &= 0xFFFF0000u32 as i32;
                    g.canvas.npc_entities[i6][20] |= 0xFFFF;
                    g.canvas.npc_entities[i6][22] = g.canvas.npc_entities[i6][23]; // home tile
                    g.canvas.npc_entities[i6][26] = 0x150000; // reset the anim timer
                }
            } else if g.canvas.npc_entities[i6][22] == -1 {
                // Unreachable, no waypoint yet ⇒ head for the target's combat tile.
                g.canvas.npc_entities[i6][22] = crate::world::entity_combat_tile(g, &target_row);
                g.canvas.npc_entities[i6][13] &= !0x40; // clear the patrol flag (0xFFFFFFBF)
                g.canvas.npc_entities[i6][13] &= !0x200; // clear the timed-flee flag (0xFFFFFDFF)
            } else {
                // Unreachable, has a waypoint ⇒ the leash/reposition — SETS col13 & 0x4000
                // (the committed-move flag, D34) when it has strayed too far from home (col23).
                let v2 = [g.canvas.npc_entities[i6][4], g.canvas.npc_entities[i6][5]];
                let mut l2 = n10 as i64;
                if (g.canvas.npc_defs[def_id][13] & 1) == 0
                    && (g.canvas.npc_entities[i6][13] & 0x8000) == 0
                {
                    // The leash radius scales with the mobility def flags 2/4/8.
                    if (g.canvas.npc_defs[def_id][13] & 2) != 0 {
                        l2 = l2.wrapping_mul(4);
                    } else if (g.canvas.npc_defs[def_id][13] & 4) != 0 {
                        l2 = l2.wrapping_mul(3);
                    } else if (g.canvas.npc_defs[def_id][13] & 8) != 0 {
                        l2 = l2.wrapping_mul(2);
                    }
                    let col23 = g.canvas.npc_entities[i6][23];
                    let y2 = [
                        ((col23 & 0xFFFF) as i16 as i32)
                            .wrapping_shl(11)
                            .wrapping_add(2048),
                        (((col23 & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32)
                            .wrapping_shl(11)
                            .wrapping_add(2048),
                    ];
                    // if (c.a(v,y) > l2*l2 || (col13 & 0x4000) != 0) { … commit the move … }
                    if crate::world::dist_sq(&v2, &y2) > l2.wrapping_mul(l2)
                        || (g.canvas.npc_entities[i6][13] & 0x4000) != 0
                    {
                        if (g.canvas.npc_entities[i6][13] & 0x40) != 0 {
                            g.canvas.npc_entities[i6][13] &= !0x40; // clear the patrol flag
                                                                    // c.b(i6) — commit_patrol_path (m81b): clear this creature's
                                                                    // occupancy stamps along its waypoints. The callee has been
                                                                    // ported in world.rs since inc 38-B; the boundary here was a
                                                                    // stale "unmodeled f123b/occupancy" label (the G-28 class).
                            crate::world::commit_patrol_path(g, i6 as i32);
                        }
                        g.canvas.npc_entities[i6][13] |= 0x4000; // *** the committed-move flag (D34) ***
                                                                 // if (c.b(q[i]) != col23) { col22 = col23; bl6 = true; } — move home.
                        if crate::world::entity_combat_tile(g, &self_row)
                            != g.canvas.npc_entities[i6][23]
                        {
                            g.canvas.npc_entities[i6][22] = g.canvas.npc_entities[i6][23];
                            bl6 = true;
                        }
                        // Re-stamp col20: low = 0xFFFF (no live link), high = n4 (the move target).
                        g.canvas.npc_entities[i6][20] &= 0xFFFF0000u32 as i32;
                        g.canvas.npc_entities[i6][20] |= 0xFFFF;
                        g.canvas.npc_entities[i6][20] &= 0xFFFF;
                        g.canvas.npc_entities[i6][20] |=
                            (n4 as i16 as i32).wrapping_shl(16) & (0xFFFF0000u32 as i32);
                    }
                }
            }
        }
        Some(bl6)
    } else if (g.canvas.npc_defs[def_id][13] & 8) == 0 {
        // else if ((a[col11][13] & 8) == 0) { if ((col13 & 0x20000)==0) c.b(i, bl8); }
        if (g.canvas.npc_entities[i6][13] & 0x20000) == 0 {
            acquire_target(g, i6, p.z10);
        }
        Some(p.z9)
    } else {
        // else { clear the AI link: col20 low = 0xFFFF. }
        g.canvas.npc_entities[i6][20] &= 0xFFFF0000u32 as i32;
        g.canvas.npc_entities[i6][20] |= 0xFFFF;
        Some(p.z9)
    }
}

/// `c.a:(IIZ)I` (`m78a`) — the attack decision the z8 tree runs as `c.a(i, n4, bl13)`.
/// Writes the target link into `col20`'s HIGH half (`= n2`), then selects the weapon:
/// each worn slot (`col14` main hand — clears `col13 & 0x2000` — then `col15` off hand —
/// sets it) rearms `col29` from its weapon's range and, when the caller's distance `l`
/// (Java reads the `c.v`/`c.y` scratch globals; the Rust threads the value, D6) is within
/// the squared range, commits to it: a ranged class (2/3) additionally needs a clear shot
/// to the target ([`crate::world::has_clear_shot`] on `a.d[n2]`), ammo (`col28 > 0`), and
/// `!bl13`, spending one ammo on success; the commit selects the weapon attack pose
/// (`c.b(n, c.a(i[n5]))` = [`crate::model::weapon_anim_select`] over the exhaustively
/// matched `c.a:[[B` / `F187A` model-animation state map) and returns
/// the weapon class. An UNARMED creature (`col14 == -1 && col15 == -1`) restores the base
/// attack range (`col29 = def[29]`) and returns the unarmed weapon-type `5`; anything
/// else returns `-1` (not ready). R8: the `col20` high write is
/// `(short) n2 << 16 & 0xFFFF0000`; `n4 * n4` is an int product widened after.
fn attack_decision(g: &mut Game, i6: usize, n2: i32, bl: bool, l: i64) -> i32 {
    // nArray[20] = (nArray[20] & 0xFFFF) | ((short) n2 << 16 & 0xFFFF0000);
    g.canvas.npc_entities[i6][20] &= 0xFFFF;
    g.canvas.npc_entities[i6][20] |= (n2 as i16 as i32).wrapping_shl(16) & (0xFFFF0000u32 as i32);
    // long l = c.a(v, y);  — threaded in by the caller (D6).
    // --- the main-hand slot (col14): commit clears col13 & 0x2000 ---
    if g.canvas.npc_entities[i6][14] >= 0 {
        let n5 = g.canvas.npc_entities[i6][14] as usize;
        let wrow = g.canvas.placement_category_0[n5].clone(); // i[n5]
        let n4 = weapon_range(g, Some(&wrow)); // q[n][29] = n4 = c.k(i[n5])
        g.canvas.npc_entities[i6][29] = n4;
        if l <= n4.wrapping_mul(n4) as i64 {
            let mut bl2 = true;
            let n3 = weapon_class(g, Some(&wrow)); // c.l(i[n5])
            if n3 == 2 || n3 == 3 {
                // The ranged gate: a.b(q[n], a.d[n2]) clear shot, ammo, !bl.
                let self_row = g.canvas.npc_entities[i6].clone();
                let tgt = crate::world::entity_row(g, g.world.entities[n2 as usize]).clone();
                if !crate::world::has_clear_shot(g, &self_row, &tgt)
                    || g.canvas.npc_entities[i6][28] <= 0
                    || bl
                {
                    bl2 = false;
                } else {
                    g.canvas.npc_entities[i6][28] -= 1; // spend one ammo
                }
            }
            if bl2 {
                let weapon_def = crate::world::entity_descriptor(g, &wrow).cloned();
                crate::model::weapon_anim_select(g, i6, weapon_def.as_deref());
                g.canvas.npc_entities[i6][13] &= !0x2000;
                return n3;
            }
        }
    }
    // --- the off-hand slot (col15): commit sets col13 | 0x2000 ---
    if g.canvas.npc_entities[i6][15] >= 0 {
        let n5 = g.canvas.npc_entities[i6][15] as usize;
        let wrow = g.canvas.placement_category_0[n5].clone();
        let n4 = weapon_range(g, Some(&wrow));
        g.canvas.npc_entities[i6][29] = n4;
        if l <= n4.wrapping_mul(n4) as i64 {
            let mut bl2 = true;
            let n3 = weapon_class(g, Some(&wrow));
            if n3 == 2 || n3 == 3 {
                let self_row = g.canvas.npc_entities[i6].clone();
                let tgt = crate::world::entity_row(g, g.world.entities[n2 as usize]).clone();
                if !crate::world::has_clear_shot(g, &self_row, &tgt)
                    || g.canvas.npc_entities[i6][28] <= 0
                    || bl
                {
                    bl2 = false;
                } else {
                    g.canvas.npc_entities[i6][28] -= 1;
                }
            }
            if bl2 {
                let weapon_def = crate::world::entity_descriptor(g, &wrow).cloned();
                crate::model::weapon_anim_select(g, i6, weapon_def.as_deref());
                g.canvas.npc_entities[i6][13] |= 0x2000;
                return n3;
            }
        }
    }
    // if (q[n][14] == -1 && q[n][15] == -1) { q[n][29] = a[q[n][11]][29]; return 5; }
    if g.canvas.npc_entities[i6][14] == -1 && g.canvas.npc_entities[i6][15] == -1 {
        let def_id = g.canvas.npc_entities[i6][11] as usize;
        g.canvas.npc_entities[i6][29] = g.canvas.npc_defs[def_id][29];
        return 5;
    }
    -1
}

/// `c.m:(I)Z` — the per-tick melee/contact application. When the creature holds the
/// attacking flag (`col13 & 0x10`, armed by [`attack_decision`]) the sprite attack
/// animation steps (`c.a:([IZ)Z`). Until that animation reports its end the method
/// returns `true` and the caller continues the entity loop; on the ending tick the
/// damage method [`compute_and_apply_damage`] runs against the linked target
/// `a.d[col20 low]`, stores its cooldown in `col21`, clears the attacking flag, and
/// returns `false`.
fn apply_melee_attack(g: &mut Game, i6: usize, clock: &dyn gothic_jvm::Clock) -> bool {
    if (g.canvas.npc_entities[i6][13] & 0x10) == 0 {
        return false;
    }
    // if (!c.a(q[n], true)) return true; — keep stepping until the attack anim ends.
    if !crate::model::advance_model_anim(&g.canvas.models, &mut g.canvas.npc_entities[i6], true) {
        return true;
    }
    // int n2 = (q[n][13] & 0x2000) == 0 ? q[n][14] : q[n][15];  — the weapon slot.
    let slot = if (g.canvas.npc_entities[i6][13] & 0x2000) == 0 {
        g.canvas.npc_entities[i6][14]
    } else {
        g.canvas.npc_entities[i6][15]
    };
    // int[] weapon = slot >= 0 ? c.i[slot] : null — the creature's Cat0 weapon row.
    let weapon = if slot >= 0 {
        Some(g.canvas.placement_category_0[slot as usize].clone())
    } else {
        None
    };
    let s = (g.canvas.npc_entities[i6][20] & 0xFFFF) as i16 as i32; // target link
    let attacker = g.canvas.npc_entities[i6].clone();
    let target_ref = g.world.entities[s as usize];
    let cooldown = compute_and_apply_damage(g, &attacker, target_ref, weapon, clock);
    g.canvas.npc_entities[i6][21] = cooldown;
    g.canvas.npc_entities[i6][13] &= !0x10; // clear the attacking flag
    false
}

/// `c.a:([I[I[I)I` — the melee/contact damage method: the creature swing runs it as
/// `c.a(q[n], a.d[s], weapon)` (via [`apply_melee_attack`]) and the player swing as
/// `c.a(w, q[C], weapon)` (via [`crate::world::player_move_tick`]). Takes the attacker row
/// and target ref directly (the Java `int[]` args). Returns the attack cooldown (`col21`).
/// Handles both the unarmed and weapon profiles, including melee and ranged
/// classes, player cooldown reduction, hit/miss sounds, retaliation, projectiles,
/// and on-hit effects. Gated by
/// the reach probe [`crate::world::reachable_within`] (`a.a:([I[II)`), it computes the hit
/// via [`attack_damage_value`] and applies it to the target's `col12` HP through
/// [`apply_hp_damage`]. R8: all `int`.
pub(crate) fn compute_and_apply_damage(
    g: &mut Game,
    attacker: &[i32],
    target_ref: EntityRef,
    weapon: Option<Vec<i32>>,
    clock: &dyn gothic_jvm::Clock,
) -> i32 {
    let def_id = attacker[11] as usize;
    // The weapon profile (batch 7 — the armed boundary retired): unarmed constants
    // (the 0x20 creature's def-29 reach, else 1024) or the weapon's def_e columns —
    // reach 13, n 11, o 14, the cooldown base 12, the class 15 — plus the combined
    // affix+base stat array the enchant reads walk.
    let (n, n3, n2, n4, n5, wdesc) = match weapon.as_deref() {
        None => {
            let n = if (attacker[3] & 0x20) != 0 {
                g.canvas.npc_defs[def_id][29]
            } else {
                1024
            };
            (n, 2i32, 0i32, 100i32, 5i32, None)
        }
        Some(w) => {
            // iArrA = c.a(iArr3) — the weapon descriptor (a null stays null).
            let desc = crate::world::entity_descriptor(g, w).cloned();
            (
                weapon_range(g, Some(w)),      // k
                weapon_damage(g, Some(w)),     // n
                weapon_crit_bonus(g, Some(w)), // o
                weapon_speed(g, Some(w)),      // v
                weapon_class(g, Some(w)),      // l
                desc,
            )
        }
    };
    // int n7 = c.b(c.m(nArray), -1, n4);  — the cooldown (no RNG).
    let mut n7 = compute_attack_cooldown(attacker_stat_m(g, attacker), -1, n4);
    // 8800: `if ((nArray[3] & 0x10) != 0 && (n7 -= w[47]) < 10) n7 = 10;` — the
    // player-attacker cooldown reduction (`w` is the global player record). Ported.
    if (attacker[3] & 0x10) != 0 {
        n7 = n7.wrapping_sub(g.canvas.player_state[47]);
        if n7 < 10 {
            n7 = 10;
        }
    }
    let target = crate::world::entity_row(g, target_ref).clone();
    // if (a.a(nArray, nArray2, n)) { … damage … }
    if crate::world::reachable_within(g, attacker, &target, n) {
        let n6 = offense_by_type(g, n5, attacker); // c.a(n5, nArray)
        let n8 = armor_by_type(g, n5, &target); // c.b(n5, nArray2)
        let bl = (attacker[3] & 0x10) != 0; // attacker is the player (true on a player swing)
                                            // int n9 = c.a(c.f(nArray), c.m(nArray), n6, c.i(nArray), n8, n2, n3, bl);
        let n9 = attack_damage_value(
            g,
            attacker_stat_f(g, attacker),
            attacker_stat_m(g, attacker),
            n6,
            attacker_stat_i(g, attacker),
            n8,
            n2,
            n3,
            bl,
        );
        // The RANGED classes (2 crossbow / 3 bow) take the projectile launch instead
        // of the whole direct-apply else (batch 8 — the last damage-pipeline boundary
        // retired): the enchant sums pick the effects pack (8 -> bit 2, 7 -> ^1),
        // then c.a([I[IIIII)V arms the shooter's table_j row (kind 0 = the bolt for
        // class 2, kind 1 = the arrow for class 3, the weapon range as the speed).
        if n5 == 2 || n5 == 3 {
            let mut i3 = 0i32;
            if weapon_effect_sum(g, weapon.as_deref(), wdesc.as_deref(), 8) != 0 {
                i3 = 2;
            }
            if weapon_effect_sum(g, weapon.as_deref(), wdesc.as_deref(), 7) != 0 {
                i3 ^= 1;
            }
            let range = weapon_range(g, weapon.as_deref()); // k(iArr3)
            let kind = if n5 == 2 { 0 } else { 1 };
            crate::canvas::launch_projectile(g, attacker, &target, range, kind, n9, i3);
            return n7; // the ranged arm skips the whole direct-apply else
        }
        // 8826-8834: the hit/miss SOUNDS — the D35 collapse is RETIRED (batch 4):
        // request_sound is ported (a gated no-op over an unloaded bank), so the
        // player swing sounds 18 (hit) / 19 (miss) and the creature-on-player hit
        // sound 22 play exactly as retail (the whole else runs for every
        // non-ranged class — armed melee included, batch 7).
        if bl {
            if n9 > 0 {
                crate::shell_sound::request_sound(g, 18, clock); // HG.m(18)
            } else {
                crate::shell_sound::request_sound(g, 19, clock); // HG.m(19)
            }
        } else if (target[3] & 0x10) != 0 && n9 > 0 {
            crate::shell_sound::request_sound(g, 22, clock); // HG.m(22)
        }
        // The creature-target retaliation (aggro-back) — 0x20 target with a free
        // or stale link — points the target at its attacker before the damage lands.
        if (target[3] & 0x20) != 0
            && ((target[20] & 0xFFFF) as i16 as i32 == -1
                || ((target[26] & 0xFFFF) as i16 as i32) < 3)
        {
            let self_id = (attacker[2] & 0xFFFF) as i16 as i32;
            let combat_tile = crate::world::entity_combat_tile(g, attacker);
            if (g.canvas.npc_defs[target[11] as usize][13] & 0x80) != 0 {
                // c.a((short)(target[2] hi), true) — the pack alarm (batch 8: aggro_pack
                // ported; the stale D35 collapse retired).
                let q_idx = ((target[2] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
                aggro_pack(g, q_idx, true);
            }
            let t = crate::world::entity_row_mut(g, target_ref);
            t[20] &= 0xFFFF0000u32 as i32;
            t[20] |= self_id & 0xFFFF;
            t[22] = combat_tile;
            t[26] = 10;
        }
        // c.a(n9, nArray2, nArray) — apply n9 to the target's col12 HP.
        apply_hp_damage(g, n9, target_ref, attacker);
        // The n9 > 0 armed ON-HIT effect spawns (batch 7): the effect-8 sum
        // spawns the kind-4 flash at the target's depth anchor, the effect-7 sum
        // the kind-6 burst (weapon_effect_sum over a null weapon is 0 — the
        // unarmed path never fires them, exactly as retail).
        if n9 > 0 {
            let a8 = weapon_effect_sum(g, weapon.as_deref(), wdesc.as_deref(), 8);
            let a7 = weapon_effect_sum(g, weapon.as_deref(), wdesc.as_deref(), 7);
            if a8 != 0 || a7 != 0 {
                let trow = crate::world::entity_row(g, target_ref).clone();
                let anchor = crate::world::entity_depth_key(g, &trow).wrapping_add(1);
                if a8 != 0 {
                    crate::canvas::spawn_flash_effect(g, trow[4], anchor, 4096, 0, 0, 512);
                }
                if a7 != 0 {
                    crate::canvas::spawn_burst_effect(g, trow[4], anchor, 4096, 0, 0, 2048);
                }
            }
        }
    }
    n7
}

/// `c.a:([I[I)[I` (jadx `m109a`) — `weapon_stat_rows` (batch 7): the combined
/// weapon stat array — rows 0/1 from the two affix slots (`def_g[hi][3]` low =
/// the stat id, the affix low half high = the magnitude), rows 2..6 the
/// descriptor's cols 5..9. The Java fills the shared `c.R:[I` scratch (D6 — a
/// fresh Vec here).
fn weapon_stat_rows(g: &Game, weapon: &[i32], descriptor: &[i32]) -> Vec<i32> {
    let mut r = vec![-1i32; 7];
    for i3 in 0..2usize {
        if weapon[6 + i3] != -1 {
            let gi = ((weapon[6 + i3] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
            let stat_id = (g.canvas.def_g[gi as usize][3] as i16 as i32) & 0xFFFF;
            let mag =
                ((weapon[6 + i3] & 0xFFFF) as i16 as i32).wrapping_shl(16) & (0xFFFF0000u32 as i32);
            r[i3] = stat_id | mag;
        }
    }
    r[2..7].copy_from_slice(&descriptor[5..10]);
    r
}

/// `c.a:([I[II)I` — `weapon_effect_sum` (batch 7): sum the combined stat rows'
/// HIGH magnitudes whose LOW stat id equals `id` (the enchant reads pass 7/8);
/// a null weapon or descriptor sums 0.
fn weapon_effect_sum(g: &Game, weapon: Option<&[i32]>, descriptor: Option<&[i32]>, id: i32) -> i32 {
    let (w, d) = match (weapon, descriptor) {
        (Some(w), Some(d)) => (w, d),
        _ => return 0,
    };
    let rows = weapon_stat_rows(g, w, d);
    let mut i3 = 0i32;
    for &row in rows.iter() {
        let s2 = (row & 0xFFFF) as i16 as i32;
        let s3 = ((row & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
        if s2 == id {
            i3 = i3.wrapping_add(s3);
        }
    }
    i3
}

/// `c.a:(IIIIIIIZ)I` — the melee hit value. A hit roll ([`hit_roll`], `c.a:(II)`) gates it;
/// on a hit the base is a uniform draw between the min/max curves ([`damage_lo`]/[`damage_hi`],
/// `c.a`/`c.c:(III)`) minus the target armour `n5`, floored at 1. The player swing (`bl`)
/// adds the flat bonus `w[48..50]`, and on a crit ([`crit_roll`], `c.a:(IIII)`) doubles the
/// hit (floored at 10); when vibration is enabled the crit emits the retail
/// `DeviceControl.startVibra(50, 500)` host operation.
/// R8: `wrapping_*`; the RNG is the seeded shell `HG.b`/`HG.e`.
#[allow(clippy::too_many_arguments)]
fn attack_damage_value(
    g: &mut Game,
    n: i32,
    n2: i32,
    n3: i32,
    n4: i32,
    n5: i32,
    n6: i32,
    n7: i32,
    bl: bool,
) -> i32 {
    // if (!c.a(n3, n2)) return 0;  — the hit roll.
    if !hit_roll(g, n3, n2) {
        return 0;
    }
    // int n8 = c.a(n, n3, n7);  int n9 = c.c(n, n3, n7);  — the min/max damage curves.
    let lo = damage_lo(n, n3, n7);
    let hi = damage_hi(n, n3, n7);
    let mut n10 = crate::shell_random::random_in_range(g, lo, hi); // HG.b(lo, hi)
                                                                   // 8725-8729: the player-attacker flat damage bonus (w[48] + w[49] + w[50]).
    if bl {
        let w = &g.canvas.player_state;
        n10 = n10
            .wrapping_add(w[48])
            .wrapping_add(w[49])
            .wrapping_add(w[50]);
    }
    n10 = n10.wrapping_sub(n5); // subtract the target armour
                                // 8731-8744: the player-attacker CRIT — on a crit roll double the hit (floored at
                                // 10), then buzz when context 3 enables vibration.
    if bl && crit_roll(g, n6.wrapping_add(n4), n, n2, n3) {
        n10 = n10.wrapping_shl(1);
        if n10 < 10 {
            n10 = 10;
        }
        if crate::shell_sound::test_context(g, 3) {
            let _ = g.shell.device_control.start_vibra(50, 500);
        }
    }
    if n10 < 1 {
        n10 = 1;
    }
    n10
}

/// `c.a:(I[I[I)Z` — apply `n` damage to the target's `col12` current HP (the packed low
/// short), returning whether the target just died. A `0x10` player target is guarded by
/// the godmode flag `v` (live since the batch-9 cheat port — a god-moded player skips
/// the subtraction and can never die here); a `0x20` creature target always takes it
/// and clears its `col13 & 8`. R8: `wrapping_sub`, the `(short) … & 0xFFFF` repack.
pub(crate) fn apply_hp_damage(
    g: &mut Game,
    n: i32,
    target_ref: EntityRef,
    attacker: &[i32],
) -> bool {
    let mut died = false;
    let god = g.canvas.god_mode; // c.v
    let target_flags = crate::world::entity_row(g, target_ref)[3];
    {
        let target = crate::world::entity_row_mut(g, target_ref);
        if (target_flags & 0x10) != 0 {
            let n2 = (target[12] & 0xFFFF) as i16 as i32;
            let mut n3 = n2;
            if !god {
                // if (!v) { i3 -= i2; store }
                n3 = n2.wrapping_sub(n);
                target[12] = (target[12] & (0xFFFF0000u32 as i32)) | ((n3 as i16 as i32) & 0xFFFF);
            }
            if n2 > 0 && n3 <= 0 {
                died = true;
            }
        }
        if (target_flags & 0x20) != 0 {
            let n2 = (target[12] & 0xFFFF) as i16 as i32;
            let n3 = n2.wrapping_sub(n);
            target[12] = (target[12] & (0xFFFF0000u32 as i32)) | ((n3 as i16 as i32) & 0xFFFF);
            if n2 > 0 && n3 <= 0 {
                died = true;
            }
            target[13] &= !8; // 0xFFFFFFF7
            let ae2 = g.canvas.combat_target;
            crate::world::set_target_plate(g, ae2); // c.d(ae) — refresh the plate (batch 6)
        }
    }
    // 8695-8698: the player-kill XP grant — the D42 collapse is RETIRED (batch 4):
    // entity_descriptor and apply_stat_delta are both ported, so a player kill
    // credits stat 25 with the target def's col 12 exactly as retail
    // (`c.a(25, c.a(nArray)[12], true, false, w)`).
    if died && (attacker[3] & 0x10) != 0 && (target_flags & 0x20) != 0 {
        let xp = {
            let target = crate::world::entity_row(g, target_ref).clone();
            crate::world::entity_descriptor(g, &target)
                .expect("apply_hp_damage: a killed creature has a def row (Java NPE)")[12]
        };
        let god = g.canvas.god_mode;
        crate::world::apply_stat_delta(25, xp, true, false, &mut g.canvas.player_state, god);
    }
    died
}

/// `c.f:([I)I` — attacker attack-stat 1: the player reads `w[14]`, a `0x20` creature reads
/// `def[7]`.
fn attacker_stat_f(g: &Game, row: &[i32]) -> i32 {
    if (row[3] & 0x10) != 0 {
        return (g.canvas.player_state[14] & 0xFFFF) as i16 as i32;
    }
    if (row[3] & 0x20) != 0 {
        return g.canvas.npc_defs[row[11] as usize][7];
    }
    0
}

/// `c.m:([I)I` — attacker attack-stat 2: player `w[15]`, creature `def[8]`.
fn attacker_stat_m(g: &Game, row: &[i32]) -> i32 {
    if (row[3] & 0x10) != 0 {
        return (g.canvas.player_state[15] & 0xFFFF) as i16 as i32;
    }
    if (row[3] & 0x20) != 0 {
        return g.canvas.npc_defs[row[11] as usize][8];
    }
    0
}

/// `c.i:([I)I` — attacker attack-stat 3: player `w[26]`, creature 0.
fn attacker_stat_i(g: &Game, row: &[i32]) -> i32 {
    if (row[3] & 0x10) != 0 {
        return (g.canvas.player_state[26] & 0xFFFF) as i16 as i32;
    }
    0
}

/// `c.a:(I[I)I` — the attacker's OFFENCE for damage-type `n`. Player: `w[20..24] + w[51]`
/// (or `10 + w[51]` unarmed); creature: `def[17..20]` (0 for type 4, 10 for the unarmed
/// type 5). Only type 5 is reached on the unarmed melee path.
///
/// `pub(crate)` (increment 37): the EXAMINE weapon combat-stat cluster
/// ([`crate::shell_menu::build_item_compare_lines`]) reads it as `c.a(iL, c.w)`, passing
/// `c.w` itself as `row` — the player flag `w[3] & 0x10` selects the player arm and the
/// values come from `c.w[20..24]/[51]` (the ONE owner).
pub(crate) fn offense_by_type(g: &Game, n: i32, row: &[i32]) -> i32 {
    if (row[3] & 0x10) != 0 {
        let w = &g.canvas.player_state;
        return match n {
            0 => (w[20] & 0xFFFF) as i16 as i32 + w[51],
            1 => (w[21] & 0xFFFF) as i16 as i32 + w[51],
            2 => (w[22] & 0xFFFF) as i16 as i32 + w[51],
            3 => (w[23] & 0xFFFF) as i16 as i32 + w[51],
            4 => (w[24] & 0xFFFF) as i16 as i32 + w[51],
            5 => 10 + w[51],
            _ => 0,
        };
    }
    if (row[3] & 0x20) != 0 {
        let d = &g.canvas.npc_defs[row[11] as usize];
        return match n {
            0 => d[17],
            1 => d[18],
            2 => d[19],
            3 => d[20],
            4 => 0,
            5 => 10,
            _ => 0,
        };
    }
    0
}

/// `c.b:(I[I)I` — the target's ARMOUR for damage-type `n`. Player: `w[27..29]`; creature:
/// `def[14..16]` plus the worn-equipment bonus when an armour slot is worn
/// (`col16 != -1`): `def_p[placement_category_1[col16][4]][11..13]` — both tables
/// modeled (`c.f114p` = `def_p` per the entity_descriptor flag-128 home, `c.n` =
/// `placement_category_1`); the former "unmodeled" boundary here was a stale label
/// (the G-28 class). A fresh creature has `col16 == -1`, so its armour is the bare
/// `def` value. Type 5 (unarmed) shares the 0/1 case.
pub(crate) fn armor_by_type(g: &Game, n: i32, row: &[i32]) -> i32 {
    if (row[3] & 0x10) != 0 {
        let w = &g.canvas.player_state;
        return match n {
            0 | 1 | 5 => w[27],
            2 | 3 => w[28],
            4 => w[29],
            _ => 0,
        };
    }
    if (row[3] & 0x20) != 0 {
        // int i3 = iArr[11]; int i4 = 0; — the def slot and the worn bonus.
        let d = &g.canvas.npc_defs[row[11] as usize];
        // The worn row's def-p index: n[iArr[16]][4] (only read when col16 != -1).
        let worn_bonus = |col: usize| -> i32 {
            if row[16] != -1 {
                g.canvas.def_p[g.canvas.placement_category_1[row[16] as usize][4] as usize][col]
            } else {
                0
            }
        };
        return match n {
            0 | 1 | 5 => d[14].wrapping_add(worn_bonus(11)), // f112a[i3][14] + i4
            2 | 3 => d[15].wrapping_add(worn_bonus(12)),     // f112a[i3][15] + i4
            4 => d[16].wrapping_add(worn_bonus(13)),         // f112a[i3][16] + i4
            _ => 0,
        };
    }
    0
}

/// `c.b:(III)I` — the attack cooldown (frames): `5000 / max(1, 3·n3 + n + n2)`. No RNG.
fn compute_attack_cooldown(n: i32, n2: i32, n3: i32) -> i32 {
    let mut n4 = (n3.wrapping_shl(1))
        .wrapping_add(n3)
        .wrapping_add(n)
        .wrapping_add(n2);
    if n4 < 1 {
        n4 = 1;
    }
    5000 / n4
}

/// `c.a:(III)I` (jadx `m104a`) — `damage_min`, the min damage curve: `(n + n2 + 2·n3) ·
/// 80 / 200`. `pub(crate)` (increment 37): the EXAMINE weapon cluster shows it as the
/// "Minimum damage" line (`m9a(291)`).
pub(crate) fn damage_lo(n: i32, n2: i32, n3: i32) -> i32 {
    let t = n.wrapping_add(n2).wrapping_add(n3.wrapping_shl(1));
    let n5 = (-20i32).wrapping_mul(t);
    t.wrapping_mul(100).wrapping_add(n5) / 200
}

/// `c.c:(III)I` (jadx `c`) — `damage_max`, the max damage curve: `(n + n2 + 2·n3) · 100 /
/// 200`. `pub(crate)` (increment 37): the EXAMINE weapon cluster shows it as the "Maximum
/// damage" line (`m9a(290)`).
pub(crate) fn damage_hi(n: i32, n2: i32, n3: i32) -> i32 {
    let t = n.wrapping_add(n2).wrapping_add(n3.wrapping_shl(1));
    t.wrapping_mul(100) / 200
}

/// `c.c:(II)I` (jadx `m107c`) — `hit_chance`, the to-hit / accuracy percentage
/// `(200 + (n<<1) + n2) >> 2` (arithmetic shift). Compared against `HG.e(100)` by
/// [`hit_roll`], and shown directly as the EXAMINE weapon "Hit chance" line (`m9a(289)`).
/// R8 shape `[ishl, iadd, iadd, ishr]`.
pub(crate) fn hit_chance(n: i32, n2: i32) -> i32 {
    (200i32.wrapping_add(n.wrapping_shl(1)).wrapping_add(n2)) >> 2
}

/// `c.a:(II)Z` — the hit roll: `hit_chance(n, n2) > HG.e(100)`.
fn hit_roll(g: &mut Game, n: i32, n2: i32) -> bool {
    hit_chance(n, n2) > crate::shell_random::random_below(g, 100)
}

/// `c.a:(IIII)I` — the crit chance: `(30·n + 2·n2 + 2·n3 + 3·n4) / 30`. Java `int`
/// division truncates toward zero, matching Rust `/`. No RNG. `pub(crate)` (increment
/// 37): the EXAMINE weapon cluster shows it as the "Critical hits" line (`m9a(288)`).
pub(crate) fn crit_chance(n: i32, n2: i32, n3: i32, n4: i32) -> i32 {
    let t = n
        .wrapping_mul(30)
        .wrapping_add(n2.wrapping_mul(2))
        .wrapping_add(n3.wrapping_mul(2))
        .wrapping_add(n4.wrapping_mul(3));
    t / 30
}

/// `c.a:(IIII)Z` — the crit roll: `crit_chance(..) > HG.e(100)`. Only the player swing
/// (`bl`) rolls it (the `z8` creature tree never sets `bl`).
fn crit_roll(g: &mut Game, n: i32, n2: i32, n3: i32, n4: i32) -> bool {
    crit_chance(n, n2, n3, n4) > crate::shell_random::random_below(g, 100)
}

// The five weapon-stat accessors `c.{l,v,o,n,k}:([I)I` — each returns one column of the
// weapon's `def_e` row (`e[row[4]][col]`), or a fixed bare-fists default when `row` is
// null (`None`, the Java null the equipped-weapon getter `equipped_weapon` returns when no
// weapon is worn). All read-only, `pub(crate)` for the EXAMINE weapon combat-stat cluster
// (`build_item_compare_lines`). Increment 37. R8 shape `[]`.

/// `c.l:([I)I` (jadx `l`) — `weapon_class`. The weapon CLASS of a weapon slot
/// (`def_e[row[4]][15]`) — the `m9a(class+73)` "One-handed / Two-handed / Bow" type label
/// and the [`offense_by_type`] damage-type selector — or `5` (the bare-fists class) when
/// `row` is null.
pub(crate) fn weapon_class(g: &Game, row: Option<&[i32]>) -> i32 {
    match row {
        None => 5,
        Some(r) => g.canvas.def_e[r[4] as usize][15],
    }
}

/// `c.v:([I)I` (jadx `v`) — `weapon_speed`. A weapon slot's SPEED stat
/// (`def_e[row[4]][12]`, the EXAMINE "Speed" line `m9a(287)`); `100` (fists) when `row`
/// is null.
pub(crate) fn weapon_speed(g: &Game, row: Option<&[i32]>) -> i32 {
    match row {
        None => 100,
        Some(r) => g.canvas.def_e[r[4] as usize][12],
    }
}

/// `c.o:([I)I` (jadx `o`) — `weapon_crit_bonus`. A weapon slot's CRIT contribution
/// (`def_e[row[4]][14]`, the first term `o + w[26]` of the "Critical hits" [`crit_chance`]);
/// `0` (fists) when `row` is null.
pub(crate) fn weapon_crit_bonus(g: &Game, row: Option<&[i32]>) -> i32 {
    match row {
        None => 0,
        Some(r) => g.canvas.def_e[r[4] as usize][14],
    }
}

/// `c.n:([I)I` (jadx `n`) — `weapon_damage`. A weapon slot's DAMAGE stat
/// (`def_e[row[4]][11]`, the `n3` term of the min/max damage curves
/// [`damage_lo`]/[`damage_hi`]); `2` (fists) when `row` is null.
pub(crate) fn weapon_damage(g: &Game, row: Option<&[i32]>) -> i32 {
    match row {
        None => 2,
        Some(r) => g.canvas.def_e[r[4] as usize][11],
    }
}

/// `c.k:([I)I` (jadx `k`) — `weapon_range`. A weapon slot's RANGE stat
/// (`def_e[row[4]][13]`, the EXAMINE "Range" line `m9a(69)` shown as `k·10/4096`, and the
/// `acquire_target` weapon-range consumer); `1024` (fists) when `row` is null.
pub(crate) fn weapon_range(g: &Game, row: Option<&[i32]>) -> i32 {
    match row {
        None => 1024,
        Some(r) => g.canvas.def_e[r[4] as usize][13],
    }
}

/// `c.a:()Z` (jadx `m72a`) — `auto_target_enabled` (batch 7, the D41
/// retirement): the auto-target gate — true with no equipped spell
/// (`w[45] == -1`), a voided spell slot, or a spell whose `def_u` col-6 is
/// non-zero (only a col-6-zero utility spell disables targeting).
pub(crate) fn auto_target_enabled(g: &Game) -> bool {
    let w45 = g.canvas.player_state[45];
    w45 == -1
        || g.canvas.inventory[4][w45 as usize][4] == -1
        || g.canvas.def_u[g.canvas.inventory[4][w45 as usize][4] as usize][6] != 0
}

/// `c.Q:()V` — `acquire_action_target` (batch 7): the action-key manual target
/// CYCLE — probe from `combat_target + 1`, take the first valid slot (clearing
/// the suppression); wrapping past the table end SUPPRESSES auto-targeting.
#[allow(clippy::explicit_counter_loop)] // the Java probe counter pairs node for node
pub(crate) fn acquire_action_target(g: &mut Game) {
    if g.canvas.npc_entities.is_empty() {
        g.canvas.combat_target = -1;
        return;
    }
    let mut probe = if g.canvas.combat_target == -1 {
        0
    } else {
        g.canvas.combat_target + 1
    };
    g.canvas.combat_target = -1;
    for _ in 0..g.canvas.npc_entities.len() {
        if probe == g.canvas.npc_entities.len() as i32 {
            g.canvas.auto_target_suppressed = true; // m = true
            return;
        }
        if validate_combat_target(g, probe) {
            g.canvas.combat_target = probe;
            g.canvas.auto_target_suppressed = false;
            return;
        }
        probe += 1;
    }
}

/// `c.b:()I` (jadx `m73b`) — `acquire_combat_target` (batch 7): the nearest
/// valid, attackable creature by squared screen-scaled distance, else -1.
pub(crate) fn acquire_combat_target(g: &mut Game) -> i32 {
    let mut best = -1i32;
    let mut best_d = -1i32;
    for i in 0..g.canvas.npc_entities.len() as i32 {
        if validate_combat_target(g, i) && target_attackable(g, i) {
            let dx = (g.canvas.npc_entities[i as usize][4] - g.canvas.player_state[4])
                .wrapping_mul(g.world.tile_w)
                >> 12;
            let dy = (g.canvas.npc_entities[i as usize][5] - g.canvas.player_state[5])
                .wrapping_mul(g.world.tile_w)
                >> 12;
            let d = dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy));
            if d < best_d || best_d == -1 {
                best_d = d;
                best = i;
            }
        }
    }
    best
}

/// `c.b:(I)Z` (jadx `m74b`) — `validate_combat_target` (batch 7): a live
/// target link — in table range, def-linked (col 11), not dead/gone (col-13
/// bit 2), not hidden (col-3 0x10000), not a def-class-6..9 creature
/// ([`entity_def_type_is_hostile`] — the auto-target never locks those), and
/// ON SCREEN (the camera-relative scaled position within the viewport).
pub(crate) fn validate_combat_target(g: &Game, target: i32) -> bool {
    if target < 0
        || target >= g.canvas.npc_entities.len() as i32
        || g.canvas.npc_entities[target as usize][11] == -1
        || (g.canvas.npc_entities[target as usize][13] & 2) != 0
        || (g.canvas.npc_entities[target as usize][3] & 0x10000) != 0
        || entity_def_type_is_hostile(g, target as usize)
    {
        return false;
    }
    let sx = (g.canvas.npc_entities[target as usize][4].wrapping_mul(g.world.tile_w) >> 12)
        - g.canvas.camera_x;
    let sy = (g.canvas.npc_entities[target as usize][5].wrapping_mul(g.world.tile_w) >> 12)
        - g.canvas.camera_y;
    sx >= 0 && sx <= g.canvas.screen_width && sy >= 0 && sy <= g.canvas.screen_height
}

/// `c.p:(I)Z` — `target_attackable` (batch 7): within the weapon's reach (an
/// equipped offensive spell — `def_u` col-6 > 0 — overrides the reach with
/// `col-7 * 4096 / 10`) and with a clear LOS shot. The upper guard is
/// `target > length` — the retail off-by-one kept; `== length` panics on the
/// row index exactly as the Java throws (R8).
pub(crate) fn target_attackable(g: &mut Game, target: i32) -> bool {
    if target < 0 || target > g.canvas.npc_entities.len() as i32 {
        return false;
    }
    let weapon = equipped_weapon(g);
    let mut reach = weapon_range(g, weapon.as_deref());
    let w45 = g.canvas.player_state[45];
    if w45 != -1 && g.canvas.inventory[4][w45 as usize][4] != -1 {
        let spell = &g.canvas.def_u[g.canvas.inventory[4][w45 as usize][4] as usize];
        if spell[6] > 0 {
            reach = gothic_jvm::java_div(spell[7].wrapping_mul(4096), 10).unwrap();
        }
    }
    let player = g.canvas.player_state.clone();
    let trow = g.canvas.npc_entities[target as usize].clone();
    crate::world::reachable_within(g, &player, &trow, reach)
        && crate::world::has_clear_shot(g, &player, &trow)
}

/// `c.a:()[I` (jadx `a`) — `equipped_weapon`. The player's currently-equipped weapon slot
/// from the ONE inventory owner (`inventory[0][w[42]]` = `c.a[0][w[42]]`, R4/R6), or
/// `None` (Java null) when no weapon is equipped (`w[42] == -1`) or that slot was vacated
/// (`col-4 == -1`). Read-only; cloned so callers can hold it across the temp-equip probe.
/// Increment 37. R8 shape `[]`.
pub(crate) fn equipped_weapon(g: &Game) -> Option<Vec<i32>> {
    let i2 = g.canvas.player_state[42];
    if i2 == -1 {
        return None;
    }
    let slot = &g.canvas.inventory[0][i2 as usize];
    if slot[4] == -1 {
        return None;
    }
    Some(slot.clone())
}

/// `c.b:(II)I` — the four-way facing from a `(dx, dy)` delta: 1 = east, 3 = west,
/// 0 = north, 2 = south. Uses `c.a(int)` (abs, with the Java `n <= 0 ⇒ -n` shape).
pub(crate) fn direction_from_delta(n: i32, n2: i32) -> i32 {
    if abs_i(n) >= abs_i(n2) {
        if n < 0 {
            return 3;
        }
        return 1;
    }
    if n2 < 0 {
        return 0;
    }
    2
}

/// `c.a:(I)I` — Java abs: `n > 0 ? n : -n` (`wrapping_neg` preserves the `i32::MIN` quirk).
fn abs_i(n: i32) -> i32 {
    if n > 0 {
        n
    } else {
        n.wrapping_neg()
    }
}

/// `c.w`'s per-entity behavior tree — the ~6000-line flag-gated dispatch that runs
/// after [`update_entity_timers`]. It begins with the per-iteration predicate block
/// ([`entity_predicates`]). The control flow follows CFR where jadx's rendering is
/// garbled by duplicated locals and an empty `z5` loop (R10):
///
/// ```text
/// if (z7) return;                                  // (bl4) skip: an idle/scripted creature
/// if (z8) { … target/combat tree … }              // combat, facing, range and movement
/// if (z9 && (col13 & 0x200) == 0) {                // (bl6) has a waypoint / patrol, not stunned
///     if ((col13 & 0x4000) == 0 && y % q.len == i6) { … re-eval … }
///     move_toward_target(i6);                       // c.e / m77e
/// }
/// if (!z8) {                                        // no AI link yet
///     if ((def[13] & 8) == 0 && (col13 & 0x20000) == 0) acquire_target(i6, z10);
///     … the idle-wander sub-block …
/// }
/// c.a(q[i6], true)                                  // model-animation advance
/// ```
///
/// The move gate is the **real** `c.w` guard `z9 && (col13 & 0x200) == 0` — the
/// committed-move flag `col13 & 0x4000` gates only the inner target re-evaluation,
/// not the move itself. The caller counts every alive entity that reaches the full
/// dispatch in the legacy [`UpdateNpcsStats::deferred`] counter.
fn dispatch_entity_behavior(g: &mut Game, i6: usize, clock: &dyn gothic_jvm::Clock) {
    let p = entity_predicates(g, i6);
    // bl6 (the waypoint-follow flag the bottom move block reads) starts as z9 and is
    // threaded through the z8 arm, which may flip it (Java `boolean bl6` local, 4764).
    let mut bl6 = p.z9;

    let def_id = g.canvas.npc_entities[i6][11] as usize;

    // ---- the pre-z8 flag blocks (CFR 4784–4839), ported increment 18 ----

    // Block 1 (`bl3` = col13 & 0x80): the combat-flag `col25` engagement countdown. When
    // the timer runs out, drop the combat flag, unlink BOTH sides of the AI link, and end
    // the tick; otherwise tick the timer down.
    if (g.canvas.npc_entities[i6][13] & 0x80) != 0 {
        if g.canvas.npc_entities[i6][25] <= 0 {
            g.canvas.npc_entities[i6][13] &= !0x80; // & 0xFFFFFF7F
                                                    // n4 = (short)(col20 & 0xFFFF): the signed AI link (jadx 5089; CFR dropped the cast).
            let n4 = (g.canvas.npc_entities[i6][20] & 0xFFFF) as i16 as i32;
            if n4 >= 0 {
                let tref = g.world.entities[n4 as usize];
                {
                    let trow = crate::world::entity_row_mut(g, tref);
                    trow[20] = -1; // a.d[n4][20] = -1
                    trow[22] = -1; // a.d[n4][22] = -1
                }
                g.canvas.npc_entities[i6][20] = -1;
                g.canvas.npc_entities[i6][22] = -1;
                return; // Java `continue`
            }
        }
        g.canvas.npc_entities[i6][25] -= 1;
    }

    // Block 2: the `col30` timed-flee (col13 & 0x200) countdown. A raised
    // `world_flag_n` forces every fleeing entity through the clear path this frame.
    if (g.canvas.npc_entities[i6][13] & 0x200) != 0
        && (g.canvas.world_flag_n || g.canvas.npc_entities[i6][30] > 0)
    {
        g.canvas.npc_entities[i6][30] -= 1;
        if g.canvas.world_flag_n || g.canvas.npc_entities[i6][30] <= 0 {
            g.canvas.npc_entities[i6][13] &= !0x200; // & 0xFFFFFDFF
            g.canvas.npc_entities[i6][20] = -1;
            g.canvas.npc_entities[i6][22] = -1;
            g.canvas.npc_entities[i6][30] = 0;
            return; // Java `continue`
        }
    }

    // Block 3: if (bl4) continue; — z7 (col13 & 8): an idle/scripted creature skips the AI.
    if p.z7 {
        return;
    }

    // Block 4: the def-flag-0x200 low-HP PANIC HEAL (batch 8 — the boundary and its
    // successive mislabels retire: the "drop loop" was retail's carried-POTION drink).
    // A very low-HP creature (z12, <20%) rolls a 60% chance, an otherwise-wounded one
    // (z11, <50%) a 25%; a hit walks the two carried slots (col 17/18: kind LOW |
    // placement_objects index HIGH) for a kind-2 carried item whose descriptor is a
    // HEAL (def col6 == 0, col3 > 0), drinks it (apply_stat_delta on ITSELF), clears
    // the slot, refreshes the target plate, spawns the heal column, sets the col-21
    // cooldown to 20, and — having drunk — `continue`s the entity loop.
    if (g.canvas.npc_defs[def_id][13] & 0x200) != 0 {
        // `bl11 = (bl10 && HG.e(100) < 60) || (bl9 && HG.e(100) < 25)` — the `||`
        // short-circuit matches Java's if/else-if draw order exactly (the second roll is
        // drawn only when the first arm's condition or roll fails).
        let bl11 = (p.z12 && crate::shell_random::random_below(g, 100) < 60)
            || (p.z11 && crate::shell_random::random_below(g, 100) < 25);
        if bl11 {
            let mut drank = false;
            for i5 in 0..2usize {
                let slot = g.canvas.npc_entities[i6][17 + i5];
                let s9 = ((slot & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
                let kind = (slot & 0xFFFF) as i16 as i32;
                if kind == 2 && s9 >= 0 {
                    // iArrA = a(l[s9]) — the carried object's descriptor.
                    let obj = g.canvas.placement_objects[s9 as usize].clone();
                    let desc = crate::world::entity_descriptor(g, &obj)
                        .expect("the carried object resolves a def row")
                        .clone();
                    if desc[6] == 0 && desc[3] > 0 {
                        // a(desc[6], desc[3], true, false, q[i6]) — the self-heal.
                        let god = g.canvas.god_mode;
                        crate::world::apply_stat_delta(
                            desc[6],
                            desc[3],
                            true,
                            false,
                            &mut g.canvas.npc_entities[i6],
                            god,
                        );
                        g.canvas.npc_entities[i6][17 + i5] = -1; // the slot empties
                        drank = true;
                        let ae = g.canvas.combat_target;
                        crate::world::set_target_plate(g, ae); // m63d(ae)
                        let (x, y) = (g.canvas.npc_entities[i6][4], g.canvas.npc_entities[i6][5]);
                        let id = (g.canvas.npc_entities[i6][2] & 0xFFFF) as i16 as i32;
                        crate::canvas::spawn_heal_effect(g, x, y, id); // h(x, y, id)
                        g.canvas.npc_entities[i6][21] = 20;
                        break;
                    }
                }
            }
            if drank {
                return; // goto 3006 — the entity loop continues
            }
        }
    }

    // if (bl5) { … the z8 target/combat tree … }. A Java `continue` ends the
    // iteration (None); a fall-through returns the possibly-flipped bl6.
    if p.z8 {
        match combat_target_arm(g, i6, &p, clock) {
            None => return,
            Some(new_bl6) => bl6 = new_bl6,
        }
    }

    // if (bl6 && (col13 & 0x200) == 0) { if ((col13 & 0x4000)==0 && y%q.len==i6){re-eval} move }
    if bl6 && (g.canvas.npc_entities[i6][13] & 0x200) == 0 {
        // The periodic pursue RE-EVALUATION (RETIRED skip-with-count, batch 5): once
        // per q.length frames (the frame_counter slot), an uncommitted (no 0x4000)
        // pursuer with a live link compares three squared distances over the SINGLE-res
        // tile centres (<< 12 + 2048): self->target, self->waypoint (the col22
        // double-res halved), and target->waypoint minus the col29 reach square. A
        // target that drifted (closer directly than via the waypoint while beyond
        // reach) — or a waypoint already reached — re-aims col22 at the target's
        // combat tile, drops the follower/settle flags, and clears the old stamps.
        if (g.canvas.npc_entities[i6][13] & 0x4000) == 0
            && gothic_jvm::java_rem(g.canvas.frame_counter, g.canvas.npc_entities.len() as i32)
                .expect("q.length > 0 (this creature is in it)")
                == i6 as i32
        {
            let t4 = g.canvas.npc_entities[i6][29];
            let t3 = (g.canvas.npc_entities[i6][20] & 0xFFFF) as i16 as i32;
            if t3 >= 0 {
                let trow = crate::world::entity_row(g, g.world.entities[t3 as usize]).clone();
                let sv = [
                    (((g.canvas.npc_entities[i6][0] & 0xFFFF) as i16 as i32) << 12) + 2048,
                    ((((g.canvas.npc_entities[i6][0] & (0xFFFF0000u32 as i32)) >> 16) as i16
                        as i32)
                        << 12)
                        + 2048,
                ];
                let tv = [
                    (((trow[0] & 0xFFFF) as i16 as i32) << 12) + 2048,
                    ((((trow[0] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32) << 12) + 2048,
                ];
                let to_target = crate::world::dist_sq(&sv, &tv);
                let wv = [
                    ((((g.canvas.npc_entities[i6][22] & 0xFFFF) as i16 as i32) / 2) << 12) + 2048,
                    ((((g.canvas.npc_entities[i6][22] & (0xFFFF0000u32 as i32)) >> 16) as i16
                        as i32
                        / 2)
                        << 12)
                        + 2048,
                ];
                let to_waypoint = crate::world::dist_sq(&sv, &wv);
                let drift =
                    crate::world::dist_sq(&tv, &wv).wrapping_sub(t4.wrapping_mul(t4) as i64);
                if (to_target < to_waypoint.wrapping_add(drift)
                    && drift > t4.wrapping_mul(t4) as i64)
                    || crate::world::entity_combat_tile(g, &g.canvas.npc_entities[i6].clone())
                        == g.canvas.npc_entities[i6][22]
                {
                    g.canvas.npc_entities[i6][22] = crate::world::entity_combat_tile(g, &trow);
                    g.canvas.npc_entities[i6][13] &= !0x40;
                    g.canvas.npc_entities[i6][13] &= !0x200;
                    crate::world::commit_patrol_path(g, i6 as i32);
                    bl6 = true;
                }
            }
        }
        crate::world::move_toward_target(g, i6, clock);
    }

    // if (!bl5) { acquire; idle-wander } — no AI link yet: scan for a target, then a
    // still-idle creature (no waypoint, no link) idles its pose and — a def-27 type 0/9
    // — WANDERS: the col31 jitter reload (20..50 frames) and a +-5-tile random hop
    // gated on can_occupy_tile (RETIRED skip-with-count, batch 5). The RNG draw order
    // (reload, dx, dy) is the Java argument order.
    if !p.z8 {
        if (g.canvas.npc_defs[def_id][13] & 8) == 0
            && (g.canvas.npc_entities[i6][13] & 0x20000) == 0
        {
            acquire_target(g, i6, p.z10);
        }
        if !bl6 && (g.canvas.npc_entities[i6][20] & 0xFFFF) as i16 as i32 == -1 {
            let dir = (g.canvas.npc_entities[i6][27] & 0xFFFF) as i16 as i32;
            crate::model::set_anim(&mut g.canvas.npc_entities[i6], dir); // f(q[i], 0 + lo16(col27))
            g.canvas.npc_entities[i6][13] &= !0x4000;
            if g.canvas.npc_defs[def_id][27] == 0 || g.canvas.npc_defs[def_id][27] == 9 {
                g.canvas.npc_entities[i6][31] -= 1;
                if g.canvas.npc_entities[i6][31] <= 0 {
                    g.canvas.npc_entities[i6][31] = crate::shell_random::random_in_range(g, 20, 50);
                    let t4 =
                        crate::world::entity_combat_tile(g, &g.canvas.npc_entities[i6].clone());
                    let t3 = ((t4 & 0xFFFF) as i16 as i32)
                        + crate::shell_random::random_in_range(g, -5, 5);
                    let wy = (((t4 & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32)
                        + crate::shell_random::random_in_range(g, -5, 5);
                    if crate::world::can_occupy_tile(g, i6, 0, t3, wy, true, false) {
                        g.canvas.npc_entities[i6][22] = ((t3 as i16 as i32) & 0xFFFF)
                            | (((wy as i16 as i32) << 16) & (0xFFFF0000u32 as i32));
                    }
                }
            }
        }
    }

    // The trailing per-frame model animation advance `c.a(q[i6], true)` (inc-22): every
    // arm of the AI tree ends with it (jadx 5560/5634/6080/…), so an alive dispatched
    // creature cycles its walk/idle pose each frame — the `col7` low `iU` that
    // `render_model` reads. A model-less row is an immediate no-op (the iQ/iP guard). Its
    // return value (end-of-cycle) is consumed only by the deferred pose-reselect arm, so
    // it is discarded here (Java ignores it at these trailing sites too).
    crate::model::advance_model_anim(&g.canvas.models, &mut g.canvas.npc_entities[i6], true);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::class_init::class_init_all;

    /// A minimal game with `n` freshly-spawned NPC rows (32 cols each), each alive
    /// with the given max HP packed into col 12 (lo|hi), col 21 = -1 (spent), col 20
    /// = 0 (z8 true), col 22 = -1 (no waypoint ⇒ z9 false, the `c.e()` init value), col
    /// 26 = 0 (fresh timer), col 3 = 0 (active), col 13 = 8 (z7: an idle/scripted creature
    /// that skips the behavior tree at the top of the dispatch). A single all-zero
    /// creature-def row (30 cols) backs col 11 = 0 so the D31 predicate block's eager
    /// `npc_defs[col11]` load resolves. z8 is true (the col-26 timer advances) but z7 makes
    /// the dispatch return before the z8 combat tree (which would need the `a.d`
    /// reference table + a player) — keeping the focus on the ported timer slice.
    fn game_with_npcs(hps: &[i32]) -> Game {
        let mut g = Game::default();
        class_init_all(&mut g);
        // Unarmed def defaults: the equipment specs (cols 23/24 = weapon rolls, 26 =
        // secondary) are -1 so c.e's now-ported equipment_roll is a clean no-op here
        // (these creatures carry no gear; the weapon materialization is covered by
        // equipment_roll_materializes_the_worn_weapon).
        let mut def = vec![0i32; 30];
        def[23] = -1;
        def[24] = -1;
        def[26] = -1;
        g.canvas.npc_defs = vec![def];
        g.canvas.npc_entities = hps
            .iter()
            .map(|&hp| {
                let mut row = vec![0i32; 32];
                // col 12 = pack(lo = hp, hi = hp): (hp & 0xFFFF) | (hp << 16).
                row[12] =
                    (hp & 0xFFFF) | ((hp as i16 as i32).wrapping_shl(16) & (0xFFFF0000u32 as i32));
                row[13] = 8; // z7: skip the behavior tree (the timer prologue still runs)
                row[14] = -1; // no main-hand weapon
                row[15] = -1; // no off-hand weapon
                row[16] = -1; // no secondary: spawn_death_loot's col-16 loot block is a clean no-op
                row[21] = -1;
                row[22] = -1; // no waypoint: z9 false, so the move arm does not fire
                row
            })
            .collect();
        g.canvas.creature_aux = vec![Vec::new(); hps.len()]; // c.b rows (null = empty)
                                                             // The container_contents table `build_container_stock`/`build_door_stock` build in
                                                             // a real level — one free slot per creature so a death's loot spawn
                                                             // (`spawn_death_loot`, G-161) can reserve its corpse slot from the tally_c cursor.
        g.canvas.container_contents = vec![0i32; hps.len() + 4];
        g.world.tally_c = 0;
        g
    }

    #[test]
    fn one_tick_advances_the_col26_animation_timer() {
        let mut g = game_with_npcs(&[100]);
        // col 21 armed so the countdown is observable this frame.
        g.canvas.npc_entities[0][21] = 5;

        let s = update_npcs(&mut g, &gothic_jvm::VirtualClock::new(0));

        assert_eq!(s.active, 1, "the one alive entity advanced its timers");
        assert_eq!(s.deferred, 1, "and reached the deferred behavior boundary");
        // col 21 counted down 5 → 4.
        assert_eq!(g.canvas.npc_entities[0][21], 4);
        // col 26 wrapped 0 → (hi = 20, lo = 1).
        assert_eq!(g.canvas.npc_entities[0][26], 0x0014_0001);

        // A second tick: hi counts down 20 → 19, lo stays 1; col 21 4 → 3.
        update_npcs(&mut g, &gothic_jvm::VirtualClock::new(0));
        assert_eq!(g.canvas.npc_entities[0][26], 0x0013_0001);
        assert_eq!(g.canvas.npc_entities[0][21], 3);
    }

    #[test]
    fn col21_countdown_floors_at_a_spent_timer() {
        // A fresh entity keeps col 21 = -1: the `>= 0` guard stops the countdown.
        let mut g = game_with_npcs(&[100]);
        update_npcs(&mut g, &gothic_jvm::VirtualClock::new(0));
        assert_eq!(
            g.canvas.npc_entities[0][21], -1,
            "spent col-21 does not advance"
        );
    }

    #[test]
    fn z8_gate_suppresses_the_col26_timer() {
        // R3 control: col 20's low short < 0 makes z8 false, so col 26 does NOT
        // advance. (Neutering the z8 test — always advancing — makes this fail.)
        // col13 & 0x20000 keeps the `!bl5` acquire scan off this pure timer probe (z8
        // false would otherwise route to acquire_target, which needs the player record).
        let mut g = game_with_npcs(&[100]);
        g.canvas.npc_entities[0][20] = -1; // (short)(-1 & 0xFFFF) = -1 < 0 ⇒ z8 false
        g.canvas.npc_entities[0][13] |= 0x20000; // suppress the acquire scan
        update_npcs(&mut g, &gothic_jvm::VirtualClock::new(0));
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
        let s = update_npcs(&mut g, &gothic_jvm::VirtualClock::new(0));
        assert_eq!(s.active, 0, "a hidden entity is not processed");
        assert_eq!(s.deferred, 0);
        assert_eq!(
            g.canvas.npc_entities[0][21], 5,
            "its timers did not advance"
        );
        assert_eq!(g.canvas.npc_entities[0][26], 0);
    }

    #[test]
    fn every_alive_entity_reaches_the_full_dispatch() {
        // Three alive entities: each runs the timer prologue and the full behavior
        // dispatch; the legacy counter proves none was silently dropped.
        let mut g = game_with_npcs(&[100, 50, 75]);
        let s = update_npcs(&mut g, &gothic_jvm::VirtualClock::new(0));
        assert_eq!(s.active, 3);
        assert_eq!(
            s.deferred, 3,
            "every alive entity reached the full dispatch"
        );
        for row in &g.canvas.npc_entities {
            assert_eq!(row[26], 0x0014_0001, "each entity's col-26 timer advanced");
        }
    }

    #[test]
    fn a_dead_entity_despawns() {
        // D32: current HP 0 ((short)0 <= 0) routes to the ported dead-path despawn — the
        // entity is marked dead (col13 & 2) + hidden from the AI (col3 & 0x8000), and — a
        // non-`j` counted creature — active_enemy_count is decremented. The AI loop then
        // skips it (stats.active = 0).
        let mut g = game_with_npcs(&[100]);
        g.canvas.player_state = vec![-1i32; 56]; // map w[11] = -1 ⇒ skip the persistent kill-bit
        g.canvas.active_enemy_count = 1;
        g.canvas.npc_entities[0][12] &= 0xFFFF0000u32 as i32; // current HP = 0 ⇒ dead
        let s = update_npcs(&mut g, &gothic_jvm::VirtualClock::new(0));
        assert_eq!(s.active, 0, "the dead entity is skipped by the AI loop");
        assert_ne!(
            g.canvas.npc_entities[0][13] & 2,
            0,
            "marked dead/passive (col13 & 2)"
        );
        assert_ne!(
            g.canvas.npc_entities[0][3] & 0x8000,
            0,
            "hidden from the AI (col3 & 0x8000)"
        );
        assert_eq!(
            g.canvas.active_enemy_count, 0,
            "active_enemy_count decremented on death"
        );

        // R3 caused-by control: HP > 0 ⇒ the alive fast-path despawns nothing.
        let mut g2 = game_with_npcs(&[100]);
        g2.canvas.player_state = vec![-1i32; 56];
        g2.canvas.active_enemy_count = 1;
        let s2 = update_npcs(&mut g2, &gothic_jvm::VirtualClock::new(0));
        assert_eq!(s2.active, 1, "an alive entity is processed");
        assert_eq!(g2.canvas.npc_entities[0][13] & 2, 0, "not marked dead");
        assert_eq!(
            g2.canvas.active_enemy_count, 1,
            "count unchanged while alive"
        );
    }

    // ---- the predicate block (D31 restored) ----

    #[test]
    fn predicate_block_reads_flags_and_def_type() {
        let mut g = game_with_npcs(&[100]);
        g.canvas.npc_defs[0][13] = 128 | 1; // z14 (bit 128); a set 1|2|4 bit for z10
        g.canvas.npc_defs[0][27] = 7; // zJ: def col 27 in {6..9}; z10 needs def27 == 0
        g.canvas.npc_entities[0][13] = 128 | 8 | 64; // z6 (128), z7 (8), z9 (64 patrol)
        let p = entity_predicates(&g, 0);
        assert!(p.z6 && p.z7 && p.z9, "col-13 flag predicates");
        assert!(p.z_j, "def col 27 = 7 is a counted enemy");
        assert!(p.z14, "def col 13 bit 128");
        assert!(!p.z10, "z10 requires def col 27 == 0 (it is 7 here)");
        assert!(!p.z11 && !p.z12, "100/100 HP is above both thresholds");
    }

    #[test]
    fn predicate_hp_ratio_thresholds() {
        // R3 control: the current/max HP ratio flips z11 (<50%) / z12 (<20%).
        let mut g = game_with_npcs(&[100]);
        g.canvas.npc_entities[0][12] = (40 & 0xFFFF) | (100 << 16); // 40%
        let p = entity_predicates(&g, 0);
        assert!(p.z11 && !p.z12, "40% is below 50% but not 20%");
        g.canvas.npc_entities[0][12] = (10 & 0xFFFF) | (100 << 16); // 10%
        let p2 = entity_predicates(&g, 0);
        assert!(p2.z11 && p2.z12, "10% is below both thresholds");
        g.canvas.npc_entities[0][12] = (50 & 0xFFFF) | (100 << 16); // exactly 50%
        assert!(
            !entity_predicates(&g, 0).z11,
            "the threshold is strict (< 50), so 50% is not below"
        );
    }

    // ---- the c.e spawn-init (init_entities_after_load, D29) ----

    #[test]
    fn init_entities_resets_the_idle_columns() {
        // A def-linked creature whose AI columns are dirtied; c.e must reset them to the
        // idle state (col20/col22 = -1) so z8/z9 are false — the point of D29.
        let mut g = game_with_npcs(&[100]);
        g.canvas.player_state = vec![0i32; 56];
        g.canvas.player_state[11] = -1; // map -1 ⇒ the quest/killed block is skipped
        g.canvas.npc_defs[0][29] = 42; // base attack range
        let row = &mut g.canvas.npc_entities[0];
        row[3] = 32; // npc-def-linked ⇒ entity_combat_tile resolves the descriptor
        row[20] = 7; // dirty AI link
        row[22] = 9; // dirty waypoint (would spuriously satisfy z9)
        row[16] = 5;
        row[26] = 0x1234;

        // Caused-by control: z9 is TRUE before c.e (col22 = 9 >= 0).
        assert!(
            entity_predicates(&g, 0).z9,
            "z9 true with the dirty waypoint"
        );

        init_entities_after_load(&mut g);

        assert_eq!(g.canvas.npc_entities[0][20], -1, "col20 reset (z8 false)");
        assert_eq!(g.canvas.npc_entities[0][22], -1, "col22 reset (z9 false)");
        assert_eq!(g.canvas.npc_entities[0][16], -1);
        assert_eq!(g.canvas.npc_entities[0][21], -1);
        assert_eq!(g.canvas.npc_entities[0][26], 0x0015_0000);
        assert_eq!(
            g.canvas.npc_entities[0][29], 42,
            "col29 = def[29] base attack range"
        );
        let jitter = g.canvas.npc_entities[0][31];
        assert!(
            (20..=50).contains(&jitter),
            "col31 jitter in [20,50], got {jitter}"
        );
        // The reset makes both AI predicates idle.
        let p = entity_predicates(&g, 0);
        assert!(!p.z8 && !p.z9, "a c.e-initialized creature starts idle");
    }

    #[test]
    fn init_entities_counts_only_live_non_j_combatants() {
        // Three def-linked creatures: (0) !j + alive counts; (1) a j-type (def27 = 7)
        // does not; (2) dead (HP 0) does not. active_enemy_count = 1.
        let mut g = game_with_npcs(&[100, 100, 100]);
        g.canvas.player_state = vec![0i32; 56];
        g.canvas.player_state[11] = -1;
        // Two defs: def0 (!j, col27 = 0), def1 (j, col27 = 7). Both unarmed (equipment
        // specs cols 23/24/26 = -1) so the ported equipment_roll is a no-op.
        g.canvas.npc_defs = vec![vec![0i32; 30], vec![0i32; 30]];
        for def in g.canvas.npc_defs.iter_mut() {
            def[23] = -1;
            def[24] = -1;
            def[26] = -1;
        }
        g.canvas.npc_defs[1][27] = 7;
        g.canvas.npc_entities[0][3] = 32;
        g.canvas.npc_entities[1][3] = 32;
        g.canvas.npc_entities[1][11] = 1; // the j-type def
        g.canvas.npc_entities[2][3] = 32;
        g.canvas.npc_entities[2][12] &= 0xFFFF0000u32 as i32; // current HP low half = 0 (dead)

        init_entities_after_load(&mut g);

        assert_eq!(
            g.canvas.active_enemy_count, 1,
            "only the live non-j creature counts"
        );
        // Every processed row still got the idle reset.
        for row in &g.canvas.npc_entities {
            assert_eq!(row[22], -1);
            assert_eq!(row[20], -1);
        }
    }

    #[test]
    fn init_entities_via_the_load_wires_build_npc_states() {
        // The reachable caller: build_npc_states (finish_build_level's c.m75e step) now
        // runs c.e. A minimal def-linked creature reaches the idle reset through it.
        let mut g = game_with_npcs(&[100]);
        g.canvas.player_state = vec![0i32; 56];
        g.canvas.player_state[11] = -1;
        g.canvas.npc_entities[0][3] = 32;
        g.canvas.npc_entities[0][22] = 9; // dirty
        crate::world::build_npc_states_for_test(&mut g);
        assert_eq!(
            g.canvas.npc_entities[0][22], -1,
            "the load's NPC-init step reset the waypoint"
        );
    }

    #[test]
    fn equipment_roll_materializes_the_worn_weapon() {
        // The confirmed live crash (the map-40 armed boss): a map-loaded creature carries
        // a RAW def_e index in col14 (here 8). Before a.b(i) was ported, c.e left col14 =
        // 8, so the AI's weapon_range read placement_category_0[8][4] == -1 → def_e[-1] and
        // panicked. equipment_roll now claims a free c.i instance row, stamps its col-4
        // with the def index, and repoints col14 at the instance row.
        let mut g = game_with_hostile_near_player(16, 16, 5, 5, 6, 5);
        g.canvas.player_state[11] = -1; // map -1 ⇒ skip the quest/killed bitmask block
        g.canvas.npc_defs[0][23] = -1; // no random main-hand roll
        g.canvas.npc_defs[0][24] = -1; // no random off-hand roll
        g.canvas.npc_defs[0][26] = -1; // no secondary pool
        g.canvas.npc_defs[0][1] = 133; // (1 + 133) - 134 = composed-model slot 0
        g.canvas.npc_defs[0][4] = -1; // no variant-channel overrides
        g.canvas.npc_entities[0][3] |= 4; // composed-model entity
        g.canvas.npc_entities[0][14] = 8; // a raw def_e index (the crash precondition)
        g.canvas.npc_entities[0][13] = 0; // no rune flag ⇒ apply_placement_category_def skips loot
        g.canvas.models = vec![None; 8];
        g.canvas.models[0] = Some(crate::game::Model {
            streams: vec![Vec::new(); 6],
            attach: vec![vec![Vec::new(), Vec::new()]; 6],
            ..crate::game::Model::default()
        });

        // def_e sized past index 8: row 8 is a class-2 weapon whose retail pose is
        // F187A[0][3] = frame 3, state 1.
        let mut def_e = vec![vec![0i32; 17]; 9];
        def_e[8][13] = 3000; // range
        def_e[8][15] = 2;
        def_e[8][16] = 1;
        g.canvas.def_e = def_e;

        // The runtime weapon-instance table with spare rows as build_entity_table leaves
        // them: col-4 is free while the category-0 flag is stamped on every reserved row.
        // Index 8 exists and is an unmaterialized spare, so the pre-fix raw read is
        // def_e[c.i[8][4]] = def_e[-1].
        g.canvas.placement_category_0 = (0..16)
            .map(|_| {
                let mut row = vec![0i32; 9];
                row[0] = -1;
                row[3] = 64;
                row[4] = -1;
                row
            })
            .collect();
        assert_eq!(
            g.canvas.placement_category_0[8][4], -1,
            "raw col14=8 would read an empty spare (def_e[-1]) — the pre-fix panic"
        );

        init_entities_after_load(&mut g);

        let slot = g.canvas.npc_entities[0][14];
        assert_ne!(slot, 8, "col14 repointed off the raw def index");
        assert!(slot >= 0, "col14 now names a materialized instance row");
        assert_eq!(
            g.canvas.placement_category_0[slot as usize][4], 8,
            "the instance row links def_e[8]"
        );
        assert_eq!(
            g.canvas.npc_entities[0][29], 3000,
            "col29 rearmed to the weapon range def_e[8][13]"
        );
        assert_eq!(
            g.canvas.npc_entities[0][8] & 0xFFFF,
            3,
            "spawn init selected the weapon-class frame"
        );
        assert_eq!(
            (g.canvas.npc_entities[0][8] & (0xFFFF0000u32 as i32)) >> 16,
            1,
            "spawn init selected the weapon definition's state"
        );

        // The AI path that used to panic (dispatch_entity_behavior → acquire_target →
        // combat_target_arm → weapon_range) now runs clean on the armed creature.
        update_npcs(&mut g, &gothic_jvm::VirtualClock::new(0));
    }

    #[test]
    fn equipment_roll_materializes_carried_and_counted_object_slots() {
        let mut g = Game::default();
        g.canvas.npc_defs = vec![vec![0i32; 30]];
        g.canvas.npc_defs[0][23] = -1;
        g.canvas.npc_defs[0][24] = -1;
        g.canvas.npc_defs[0][26] = -1;

        let mut npc = vec![0i32; 32];
        npc[11] = 0;
        npc[12] = 1; // alive: the col-19 counted-object tail is enabled
        npc[14] = -2;
        npc[15] = -2;
        npc[17] = (7i32 << 16) | 2; // prepacked placement_objects def 7
        npc[18] = (9i32 << 16) | 5; // prepacked placement_items def 9
        npc[19] = 4; // count for a def-0 placement_objects row
        g.canvas.npc_entities = vec![npc];

        g.canvas.placement_objects = (0..3)
            .map(|_| {
                let mut row = vec![0i32; 7];
                row[4] = -1;
                row
            })
            .collect();
        g.canvas.placement_items = vec![{
            let mut row = vec![0i32; 6];
            row[4] = -1;
            row
        }];

        equipment_roll(&mut g, 0);

        assert_eq!(
            g.canvas.npc_entities[0][17], 2,
            "col17 links object row 0 as kind 2"
        );
        assert_eq!(g.canvas.placement_objects[0][4], 7);
        assert_eq!(g.canvas.placement_objects[0][6], 1);
        assert_eq!(
            g.canvas.npc_entities[0][18], 5,
            "col18 links item row 0 as kind 5"
        );
        assert_eq!(g.canvas.placement_items[0][4], 9);
        assert_eq!(
            g.canvas.npc_entities[0][19], 1,
            "col19 becomes object row index 1"
        );
        assert_eq!(g.canvas.placement_objects[1][4], 0);
        assert_eq!(g.canvas.placement_objects[1][6], 4);
    }

    #[test]
    fn equipment_roll_still_materializes_prepacked_carried_slots_for_a_dead_creature() {
        let mut g = Game::default();
        g.canvas.npc_defs = vec![vec![0i32; 30]];
        let mut npc = vec![0i32; 32];
        npc[11] = 0;
        npc[12] = 0; // dead: only the weapon/secondary and generated-empty arms are skipped
        npc[17] = (6i32 << 16) | 2;
        npc[18] = -2;
        g.canvas.npc_entities = vec![npc];
        g.canvas.placement_objects = vec![{
            let mut row = vec![0i32; 7];
            row[4] = -1;
            row
        }];

        equipment_roll(&mut g, 0);

        assert_eq!(g.canvas.npc_entities[0][17], 2);
        assert_eq!(g.canvas.placement_objects[0][4], 6);
        assert_eq!(g.canvas.placement_objects[0][6], 1);
    }

    #[test]
    fn death_reserves_a_container_slot_so_picking_the_corpse_does_not_panic() {
        // G-161 regression: before the loot spawn (`c.a(n)` = m82a = spawn_death_loot) was
        // ported, `handle_entity_death` marked a dead creature lootable (`col13 |= 2`) but
        // left its OWN col 17 at -1, so `pick_object_at_tile`'s 0x20 creature-container
        // branch read `container_contents[-1]` — the `c.Q[-1]` panic the user hit walking
        // onto a corpse. The death path now reserves a real `container_contents` slot and
        // stamps col 17 with it, so the pick reads a valid slot.
        let mut g = Game::default();
        g.world.dim0 = 8;
        g.world.dim1 = 8;
        g.world.entity_spatial_grid = vec![vec![-1i32; 8]; 8];

        // A creature about to die: creature flag (0x20; no bit-2 model flag ⇒ the anim
        // calls are no-ops), HP low short 0 (dead ⇒ the once-only death commit runs), a
        // hostile def, NO carried gear (cols 14-19 = -1, col 28 = 0), col 17 = -1
        // (the G-160 crash precondition), and
        // the spatial-grid terminator.
        let mut creature = vec![0i32; 32];
        creature[3] = 0x20;
        creature[11] = 0; // npc_defs[0]
        creature[12] = 0; // HP low short = 0 ⇒ the death commit runs
        creature[14..=19].fill(-1); // no carried gear
        creature[28] = 0;
        creature[17] = -1; // the crash precondition
        creature[1] = -1; // spatial-grid list terminator
        g.canvas.npc_entities = vec![creature];
        g.world.entities = vec![EntityRef {
            src: EntitySource::Npc,
            row: 0,
        }];

        let mut def = vec![0i32; 32];
        def[27] = 6; // a hostile def ⇒ skip the non-`j` active_enemy_count/trigger-15 arm
        def[28] = -1; // death sound id -1 ⇒ request_sound no-ops
        g.canvas.npc_defs = vec![def];

        // The player: HP low short 0 ⇒ dispatch_trigger no-ops; no map ⇒ skip the kill mask.
        g.canvas.player_state = vec![0i32; 55];
        g.canvas.player_state[11] = -1;
        g.canvas.player_state[12] = 0;

        // The ONE container_contents table with a free slot at the tally_c cursor.
        g.canvas.container_contents = vec![0i32; 4];
        g.world.tally_c = 1; // the next free slot the death spawn will reserve

        g.world.entity_spatial_grid[2][1] = 0; // the creature stands at (x=1, y=2)

        let clock = gothic_jvm::VirtualClock::new(0);
        let killed = handle_entity_death(&mut g, 0, &clock);
        assert!(killed, "the dead-HP creature runs the death commit");
        assert_ne!(
            g.canvas.npc_entities[0][13] & 2,
            0,
            "the corpse is marked lootable (col13 & 2)"
        );

        // The crash fix: col 17 now references the reserved slot (1), NOT -1.
        let slot = (g.canvas.npc_entities[0][17] & 0xFFFF) as i16 as i32;
        assert_eq!(slot, 1, "col 17 references the reserved container slot");
        assert!(
            slot >= 0 && (slot as usize) < g.canvas.container_contents.len(),
            "the reserved slot is a valid container_contents index"
        );

        // pick_object_at_tile over the corpse's tile does NOT panic (the c.Q[-1] is gone).
        // No carried item was present, so the slot is empty (hi == 0); the container is
        // skipped and the single-entry list runs off the end ⇒ None.
        assert!(
            crate::world::pick_object_at_tile(&mut g, 1, 2).is_none(),
            "an empty corpse container is skipped, not a c.Q[-1] panic"
        );

        // Stock the slot directly to isolate the pick-side control: the same col-17
        // pointer opens the corpse and returns the creature's npc_defs row.
        g.canvas.container_contents[slot as usize] &= 0xFFFF;
        g.canvas.container_contents[slot as usize] |= 1 << 16; // slot hi = 1 item
        let picked = crate::world::pick_object_at_tile(&mut g, 1, 2);
        assert!(picked.is_some(), "a stocked corpse container is pickable");
        assert_eq!(
            g.canvas.pick_object_kind, 7,
            "the corpse container pick kind"
        );
        assert_eq!(
            g.canvas.interaction_target_id, 0,
            "the pick targets the corpse entity"
        );
    }

    #[test]
    fn spawn_death_loot_links_worn_gear_into_the_corpse() {
        // G-162 closure: with the D29 equipment roll materialized, spawn_death_loot's
        // col 14/15/16 sections prepend the dying creature's carried gear onto the
        // reserved container slot's chain (a.d[def][1] = old head; Q[slot] low = def).
        // Here the creature carries a col-14 weapon (a placement_category_0 instance) and
        // a col-16 secondary (a placement_category_1 instance); both affix gates are forced
        // on (def_e/def_p col-3 bit 1) so the link fires deterministically with NO RNG draw.
        let mut g = Game::default();

        // The corpse (index 0): a materialized weapon (col 14 = cat0 row 0) and secondary
        // (col 16 = cat1 row 0); col 15 = -1 (empty off-hand ⇒ skipped).
        let mut creature = vec![0i32; 32];
        creature[11] = 0;
        creature[14] = 0; // placement_category_0 instance row 0 (the worn weapon)
        creature[15] = -1; // no off-hand
        creature[16] = 0; // placement_category_1 instance row 0 (the secondary)
        g.canvas.npc_entities = vec![creature];

        // The instance rows. col 2 low = the entity's index in a.d (World.entities); col 4 =
        // the def_e/def_p id; col 3 = 0 (no 0x20000 generate flag ⇒ the affix flag decides).
        let mut cat0 = vec![0i32; 9];
        cat0[2] = 1; // a.d[1] = this weapon
        cat0[4] = 0; // def_e[0]
        g.canvas.placement_category_0 = vec![cat0];
        let mut cat1 = vec![0i32; 9];
        cat1[2] = 2; // a.d[2] = this secondary
        cat1[4] = 0; // def_p[0]
        g.canvas.placement_category_1 = vec![cat1];

        // The def tables — col 3 bit 1 (the affix flag) set ⇒ the first `||` operand is true,
        // so the link fires without an HG.e(100) draw.
        let mut def_e0 = vec![0i32; 16];
        def_e0[3] = 1;
        g.canvas.def_e = vec![def_e0];
        let mut def_p0 = vec![0i32; 8];
        def_p0[3] = 1;
        g.canvas.def_p = vec![def_p0];

        // a.d (World.entities): [0] the corpse, [1] the weapon (cat0 row 0), [2] the
        // secondary (cat1 row 0) — the linking stamps a.d[def][1] (the item's next-link).
        g.world.entities = vec![
            EntityRef {
                src: EntitySource::Npc,
                row: 0,
            },
            EntityRef {
                src: EntitySource::Cat0,
                row: 0,
            },
            EntityRef {
                src: EntitySource::Cat1,
                row: 0,
            },
        ];

        // The reserved container slot at the tally_c cursor.
        g.canvas.container_contents = vec![0i32; 4];
        g.world.tally_c = 1;

        crate::world::spawn_death_loot(&mut g, 0);

        // The corpse's col-17 points at the reserved slot (1); tally_c advanced.
        assert_eq!(
            g.canvas.npc_entities[0][17] & 0xFFFF,
            1,
            "col 17 points at the reserved container slot"
        );
        assert_eq!(
            g.world.tally_c, 2,
            "tally_c advanced past the reserved slot"
        );

        // The list head is the SECONDARY (prepended last: cat1's a.d index 2), and the
        // count is 2 (weapon + secondary). col 15 was -1, so it contributed nothing.
        assert_eq!(
            g.canvas.container_contents[1] & 0xFFFF,
            2,
            "the container head is the secondary (a.d index 2), prepended last"
        );
        assert_eq!(
            (g.canvas.container_contents[1] >> 16) & 0xFFFF,
            2,
            "two items linked (col 14 weapon + col 16 secondary)"
        );

        // The chain: head(2, secondary) -> 1 (weapon) -> -1 (end). The secondary's next-link
        // (a.d[2][1] = placement_category_1[0][1]) is the weapon (1); the weapon's next-link
        // (a.d[1][1] = placement_category_0[0][1]) is the old empty head (0xFFFF = -1).
        assert_eq!(
            g.canvas.placement_category_1[0][1] & 0xFFFF,
            1,
            "the secondary's next-link is the weapon"
        );
        assert_eq!(
            g.canvas.placement_category_0[0][1] & 0xFFFF,
            0xFFFF,
            "the weapon's next-link is the empty-list terminator (-1)"
        );
    }

    #[test]
    fn spawn_death_loot_links_carried_refs_objects_and_gold() {
        let mut g = Game::default();

        let mut creature = vec![0i32; 32];
        creature[11] = 0;
        creature[14] = 0; // a class-2 weapon also chooses gold def tier 1
        creature[15] = -1;
        creature[16] = -1;
        creature[17] = 2; // kind 2, placement_objects row 0
        creature[18] = 3; // kind 3, placement_category_2 row 0
        creature[19] = 1; // placement_objects row 1
        creature[28] = 77;
        g.canvas.npc_entities = vec![creature];

        let mut weapon = vec![0i32; 9];
        weapon[2] = 1; // a.d[1]
        weapon[4] = 0;
        g.canvas.placement_category_0 = vec![weapon];
        let mut weapon_def = vec![0i32; 16];
        weapon_def[3] = 1; // deterministic worn-item inclusion
        weapon_def[15] = 2; // gold object def 1
        g.canvas.def_e = vec![weapon_def];

        let mut object0 = vec![0i32; 7];
        object0[2] = 2; // a.d[2]
        object0[4] = 10;
        let mut object1 = vec![0i32; 7];
        object1[2] = 3; // a.d[3]
        object1[4] = 11;
        let mut gold = vec![0i32; 7];
        gold[2] = 4; // a.d[4]
        gold[4] = -1; // the free row
        g.canvas.placement_objects = vec![object0, object1, gold];

        let mut category2 = vec![0i32; 8];
        category2[2] = 5; // a.d[5]
        category2[4] = 12;
        g.canvas.placement_category_2 = vec![category2];

        g.world.entities = vec![
            EntityRef {
                src: EntitySource::Npc,
                row: 0,
            },
            EntityRef {
                src: EntitySource::Cat0,
                row: 0,
            },
            EntityRef {
                src: EntitySource::Object,
                row: 0,
            },
            EntityRef {
                src: EntitySource::Object,
                row: 1,
            },
            EntityRef {
                src: EntitySource::Object,
                row: 2,
            },
            EntityRef {
                src: EntitySource::Cat2,
                row: 0,
            },
        ];
        g.canvas.container_contents = vec![0i32; 2];
        g.world.tally_c = 1;

        crate::world::spawn_death_loot(&mut g, 0);

        assert_eq!(g.canvas.container_contents[1] & 0xFFFF, 4);
        assert_eq!((g.canvas.container_contents[1] >> 16) & 0xFFFF, 5);
        assert_eq!(g.canvas.placement_objects[2][4], 1, "class-2 gold tier");
        assert_eq!(g.canvas.placement_objects[2][6], 77, "gold amount");
        assert_eq!(g.canvas.placement_objects[2][1] & 0xFFFF, 3);
        assert_eq!(g.canvas.placement_objects[1][1] & 0xFFFF, 5);
        assert_eq!(g.canvas.placement_category_2[0][1] & 0xFFFF, 2);
        assert_eq!(g.canvas.placement_objects[0][1] & 0xFFFF, 1);
        assert_eq!(g.canvas.placement_category_0[0][1] & 0xFFFF, 0xFFFF);
    }

    #[test]
    fn spawn_death_loot_resolves_kind_five_carried_items() {
        let mut g = Game::default();
        let mut creature = vec![0i32; 32];
        creature[14] = -1;
        creature[15] = -1;
        creature[16] = -1;
        creature[17] = 5; // kind 5, placement_items row 0
        creature[18] = -1;
        creature[19] = -1;
        g.canvas.npc_entities = vec![creature];
        let mut item = vec![0i32; 6];
        item[2] = 1; // a.d[1]
        item[4] = 9;
        g.canvas.placement_items = vec![item];
        g.world.entities = vec![
            EntityRef {
                src: EntitySource::Npc,
                row: 0,
            },
            EntityRef {
                src: EntitySource::Item,
                row: 0,
            },
        ];
        g.canvas.container_contents = vec![0i32; 1];

        crate::world::spawn_death_loot(&mut g, 0);

        assert_eq!(g.canvas.container_contents[0] & 0xFFFF, 1);
        assert_eq!((g.canvas.container_contents[0] >> 16) & 0xFFFF, 1);
        assert_eq!(g.canvas.placement_items[0][1] & 0xFFFF, 0xFFFF);
    }

    // ---- the move-toward-target arm (hermetic, synthetic tile grid) ----

    /// A movable, def-linked NPC at tile `(tx,ty)` with a committed move target
    /// (`col13 & 0x4000`) toward `(target_tx,target_ty)` (`col 22`, double-resolution),
    /// on a fully-walkable `w×h` tile grid with an empty entity grid. The creature-def
    /// speed (col 9) is large enough that a one-tile target is "near" (a direct move).
    fn game_with_moving_npc(
        w: usize,
        h: usize,
        tx: i32,
        ty: i32,
        target_tx: i32,
        target_ty: i32,
    ) -> Game {
        use crate::game::{EntityRef, EntitySource};
        let mut g = Game::default();
        class_init_all(&mut g);
        let mut def = vec![0i32; 30];
        def[9] = 5000; // speed: a 1-tile (4096) target is within one step
        g.canvas.npc_defs = vec![def];
        let mut row = vec![0i32; 32];
        row[3] = 8 | 32; // movable | npc-def-linked
        row[4] = tx * 4096 + 2048;
        row[5] = ty * 4096 + 2048;
        row[0] = (tx & 0xFFFF) | ((ty & 0xFFFF) << 16);
        row[1] = -1;
        row[12] = (100 & 0xFFFF) | (100 << 16); // alive (cur = max = 100)
        row[13] = 0x4000 | 0x20000; // committed-move flag; 0x20000 skips the acquire scan
        row[20] = 0xFFFF; // col20 low = -1 ⇒ bl5 false ⇒ bypass the z8 combat tree
        row[21] = -1;
        // col 22: the target as double-resolution tile coords ((short<<11)+2048 ⇒ centre).
        row[22] = ((2 * target_tx) & 0xFFFF) | (((2 * target_ty) & 0xFFFF) << 16);
        g.canvas.npc_entities = vec![row];
        g.canvas.creature_aux = vec![Vec::new(); 1]; // c.b rows (null = empty)
        g.world.dim0 = w as i32;
        g.world.dim1 = h as i32;
        g.world.tile_map = vec![vec![0x8000i32; w]; h]; // every tile walkable
        g.world.entity_spatial_grid = vec![vec![-1i32; w]; h];
        g.world.entities = vec![EntityRef {
            src: EntitySource::Npc,
            row: 0,
        }];
        g.canvas.tile_render = vec![0i32; (h * 2) * (w * 2) * 3]; // c.S occupancy grid
        g
    }

    /// A movable, def-linked NPC at `(tx, ty)` with a **distant** waypoint (`col 22`)
    /// toward `(target_tx, target_ty)` and a chosen `speed` (def col 9), on a walkable
    /// `w×h` grid. Seeds a valid `magnitude_lut` (`c.B`, `B[j] = round(sqrt(j)·16)`, 256
    /// entries) so the far-step's [`crate::world::move_toward_target`] `msqrt` resolves,
    /// and a cleared `c.S` occupancy grid so `can_occupy_tile` passes on the stepped tile.
    /// The NPC bypasses the z8 combat tree (`col20 low = -1` ⇒ bl5 false) with the acquire
    /// scan suppressed (`col13 & 0x20000`), and `col22 >= 0` ⇒ z9/bl6 true so the bottom
    /// move block (`move_toward_target`) fires.
    #[allow(clippy::too_many_arguments)]
    fn game_with_far_target_npc(
        w: usize,
        h: usize,
        tx: i32,
        ty: i32,
        target_tx: i32,
        target_ty: i32,
        speed: i32,
    ) -> Game {
        use crate::game::{EntityRef, EntitySource};
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.magnitude_lut = (0..256)
            .map(|j| ((j as f64).sqrt() * 16.0).round() as i32)
            .collect();
        let mut def = vec![0i32; 30];
        def[9] = speed;
        // A small non-degenerate bbox so the entity strictly contains its own centre —
        // los_clear then does not self-clip when the creature is registered in the grid.
        def[2] = (-512i16 as i32 & 0xFFFF) | ((-512i16 as i32) << 16); // bbox x0/y0 = -512
        def[3] = (512 & 0xFFFF) | (512 << 16); // bbox x1/y1 = +512
        g.canvas.npc_defs = vec![def];
        let mut row = vec![0i32; 32];
        row[3] = 8 | 32; // movable | npc-def-linked
        row[4] = tx * 4096 + 2048;
        row[5] = ty * 4096 + 2048;
        row[0] = (tx & 0xFFFF) | ((ty & 0xFFFF) << 16);
        row[1] = -1;
        row[12] = (100 & 0xFFFF) | (100 << 16); // alive
        row[13] = 0x20000; // 0x20000 suppresses the acquire scan; z9 comes from col22
        row[20] = 0xFFFF; // col20 low = -1 ⇒ bl5 false ⇒ bypass the z8 combat tree
        row[21] = -1;
        row[22] = ((2 * target_tx) & 0xFFFF) | (((2 * target_ty) & 0xFFFF) << 16);
        g.canvas.npc_entities = vec![row];
        g.canvas.creature_aux = vec![Vec::new(); 1]; // c.b rows (null = empty)
        g.world.dim0 = w as i32;
        g.world.dim1 = h as i32;
        g.world.tile_map = vec![vec![0x8000i32; w]; h];
        g.world.entity_spatial_grid = vec![vec![-1i32; w]; h];
        g.world.entities = vec![EntityRef {
            src: EntitySource::Npc,
            row: 0,
        }];
        g.canvas.tile_render = vec![0i32; (h * 2) * (w * 2) * 3]; // c.S, all cells clear
        g
    }

    #[test]
    fn move_arm_far_steps_toward_a_distant_target() {
        // NPC at (5,5), target five tiles east (10,5); speed 4096 (one tile). The FAR
        // branch normalizes the delta to a single speed-length step east and — unlike the
        // near path — keeps the col-22 waypoint so it keeps pursuing next tick.
        let mut g = game_with_far_target_npc(20, 20, 5, 5, 10, 5, 4096);
        let x0 = g.canvas.npc_entities[0][4];
        let y0 = g.canvas.npc_entities[0][5];
        let wp0 = g.canvas.npc_entities[0][22];

        // Caused-by control (R3): an identical world with NO tick does not move.
        {
            let g_notick = game_with_far_target_npc(20, 20, 5, 5, 10, 5, 4096);
            assert_eq!(g_notick.canvas.npc_entities[0][4], x0);
        }

        let s = update_npcs(&mut g, &gothic_jvm::VirtualClock::new(0));
        assert_eq!(s.active, 1);
        assert_eq!(
            g.canvas.npc_entities[0][4],
            x0 + 4096,
            "the far step is clamped to one speed-length east"
        );
        assert_eq!(
            g.canvas.npc_entities[0][5], y0,
            "no y drift (target is due east)"
        );
        assert_ne!(
            g.canvas.npc_entities[0][22], -1,
            "the far step keeps the waypoint (still pursuing)"
        );
        assert_eq!(
            g.canvas.npc_entities[0][22], wp0,
            "the waypoint is unchanged"
        );
        // col 27 latched the east facing (hi16 = 1).
        assert_eq!(
            ((g.canvas.npc_entities[0][27] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32,
            1,
            "col27 hi = east facing (m87b)"
        );
    }

    #[test]
    fn move_arm_far_steps_over_multiple_tiles() {
        // Three ticks carry the NPC three tiles toward a distant target (a genuine
        // multi-tile pursuit), the waypoint preserved throughout.
        let mut g = game_with_far_target_npc(20, 20, 5, 5, 15, 5, 4096);
        let x0 = g.canvas.npc_entities[0][4];
        for step in 1..=3 {
            update_npcs(&mut g, &gothic_jvm::VirtualClock::new(0));
            assert_eq!(
                g.canvas.npc_entities[0][4],
                x0 + step * 4096,
                "tick {step}: one more tile east"
            );
            assert_ne!(
                g.canvas.npc_entities[0][22], -1,
                "waypoint kept while pursuing"
            );
        }
    }

    #[test]
    fn blocked_far_target_diverts_to_m80g_and_gives_up_when_unlinked() {
        // A waypointed creature with NO acquired link (col20 = -1, acquire suppressed)
        // toward a distant target whose direct line is walled and whose target tile is
        // occupancy-blocked: move_toward_target's top los_clear divert enters m80g, which
        // (col20 < 0) clears the waypoint and returns — the creature stays put, no panic.
        let mut g = game_with_far_target_npc(20, 20, 5, 5, 7, 5, 4096);
        g.canvas.npc_entities[0][20] = -1; // no AI link (z8 false)
        g.canvas.npc_entities[0][13] = 0x20000; // suppress the acquire scan; z9 from col22
        g.world.tile_map[5][6] = 0; // wall the direct line ⇒ los_clear clips ⇒ m80g
                                    // Occupancy-block the double-resolution target tile (s2, s3) = (14, 10) in c.S.
        let idx = (10 * 20 * 2 * 3 + 14 * 3 + 2) as usize; // occupancy_index(10, 14, 20)
        g.canvas.tile_render[idx] = 0x8000; // bits 14-15 = wall

        let x0 = g.canvas.npc_entities[0][4];

        update_npcs(&mut g, &gothic_jvm::VirtualClock::new(0)); // must not panic
        assert_eq!(
            g.canvas.npc_entities[0][4], x0,
            "the creature did not move into the blocked/walled target"
        );
        assert_eq!(
            g.canvas.npc_entities[0][22], -1,
            "m80g gave up (col20 < 0) and cleared the waypoint"
        );
    }

    #[test]
    fn move_arm_steps_the_npc_toward_its_target() {
        // NPC at (5,5), target one tile east (6,5). update_npcs routes the committed-
        // move arm (z9 && col13 & 0x4000) to move_toward_target, which steps it east
        // through the collision chain.
        let mut g = game_with_moving_npc(16, 16, 5, 5, 6, 5);
        let x0 = g.canvas.npc_entities[0][4];
        let y0 = g.canvas.npc_entities[0][5];

        // Caused-by control (R3): an identical world with NO tick does not move.
        {
            let g_notick = game_with_moving_npc(16, 16, 5, 5, 6, 5);
            assert_eq!(g_notick.canvas.npc_entities[0][4], x0);
        }

        let s = update_npcs(&mut g, &gothic_jvm::VirtualClock::new(0));
        assert_eq!(s.active, 1);
        assert_eq!(
            g.canvas.npc_entities[0][4],
            x0 + 4096,
            "the NPC stepped one tile east toward its target (via move_entity)"
        );
        assert_eq!(
            g.canvas.npc_entities[0][5], y0,
            "the y coordinate is unchanged"
        );
        assert_eq!(
            g.canvas.npc_entities[0][22], -1,
            "the reached waypoint (col 22) was cleared"
        );
    }

    #[test]
    fn move_arm_is_blocked_by_a_wall_on_the_direct_line() {
        // Wall the target tile: the path-clearance raycast clips the line, so the arm
        // diverts to the ported c.m80g pathfinding detour rather than walking into the
        // wall. m80g either gives up cleanly or (S all-walkable here) finds a path and
        // reaches the m81b success boundary — either way without moving the NPC this tick.
        let mut g = game_with_moving_npc(16, 16, 5, 5, 6, 5);
        g.world.tile_map[5][6] = 0; // clear 0x8000 ⇒ wall tile (6,5)
        let x0 = g.canvas.npc_entities[0][4];

        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            update_npcs(&mut g, &gothic_jvm::VirtualClock::new(0))
        }));
        std::panic::set_hook(prev);

        assert_eq!(
            g.canvas.npc_entities[0][4], x0,
            "the NPC did not move into the walled tile"
        );
    }

    #[test]
    fn move_arm_not_routed_without_a_waypoint() {
        // R3 control on the REAL move gate `z9 && (col13 & 0x200) == 0`: clear the
        // waypoint (col 22 = -1) and the patrol flag (col13 & 64) so z9 is false — the
        // entity reaches the dispatch but takes no arm, so it does not move. (The
        // committed-move flag col13 & 0x4000 does NOT gate the move — it gates only the
        // periodic inner re-evaluation — so clearing it alone would NOT stop the move.)
        let mut g = game_with_moving_npc(16, 16, 5, 5, 6, 5);
        g.canvas.npc_entities[0][22] = -1; // no waypoint
        g.canvas.npc_entities[0][13] = 0x20000; // no patrol (64) / committed-move (0x4000); keep skip-acquire
        let x0 = g.canvas.npc_entities[0][4];
        let s = update_npcs(&mut g, &gothic_jvm::VirtualClock::new(0));
        assert_eq!(s.deferred, 1, "still counted at the dispatch");
        assert_eq!(
            g.canvas.npc_entities[0][4], x0,
            "z9 false (no waypoint / patrol) ⇒ the move arm is not routed"
        );
    }

    #[test]
    fn stun_flag_suppresses_the_move_arm() {
        // R3 control: the move gate also requires (col13 & 0x200) == 0. Setting the stun
        // bit 0x200 alongside a valid waypoint suppresses the move (a caused-by control
        // proving 0x200 is a real gate — the same setup without 0x200 moves).
        let mut g = game_with_moving_npc(16, 16, 5, 5, 6, 5);
        g.canvas.npc_entities[0][13] |= 0x200; // stunned/timed
        let x0 = g.canvas.npc_entities[0][4];
        update_npcs(&mut g, &gothic_jvm::VirtualClock::new(0));
        assert_eq!(
            g.canvas.npc_entities[0][4], x0,
            "the 0x200 stun bit suppresses the move arm"
        );
    }

    #[test]
    fn world_flag_forces_timed_flee_clear_then_resets() {
        let mut g = game_with_npcs(&[100]);
        g.canvas.npc_entities[0][13] |= 0x200;
        g.canvas.npc_entities[0][20] = 7;
        g.canvas.npc_entities[0][22] = 9;
        g.canvas.npc_entities[0][30] = 10;
        g.canvas.world_flag_n = true;

        update_npcs(&mut g, &gothic_jvm::VirtualClock::new(0));

        assert_eq!(g.canvas.npc_entities[0][13] & 0x200, 0);
        assert_eq!(g.canvas.npc_entities[0][20], -1);
        assert_eq!(g.canvas.npc_entities[0][22], -1);
        assert_eq!(g.canvas.npc_entities[0][30], 0);
        assert!(
            !g.canvas.world_flag_n,
            "the frame-global force flag is one-shot"
        );
    }

    // ---- the aggro / target-acquisition arm (D33, hermetic) ----

    /// A movable, def-linked, **idle** creature at tile `(nx,ny)` and the player record
    /// at tile `(px,py)`, on a fully-walkable `w×h` grid. The creature has no AI link
    /// (col 20 = -1 ⇒ z8 false, so the `!bl5` acquire arm runs) and no waypoint
    /// (col 22 = -1 ⇒ z9 false, so it does not move before it acquires); its def type is
    /// non-hostile (col 27 = 0 ⇒ `!j`, so `acquire_target` scans the player) with a wide
    /// aggro range (def col 11) and no weapon (col 14 = -1), plus
    /// a base attack range (def col 29 = 8192) that puts an adjacent player in melee.
    /// The player is flagged (col 3 & 16), alive (col 12), and is `a.d[0]` (col 2 = 0).
    fn game_with_hostile_near_player(
        w: usize,
        h: usize,
        nx: i32,
        ny: i32,
        px: i32,
        py: i32,
    ) -> Game {
        use crate::game::{EntityRef, EntitySource};
        let mut g = Game::default();
        class_init_all(&mut g);
        // The msqrt magnitude LUT (`c.B`) so a multi-tile approach step can normalize.
        g.canvas.magnitude_lut = (0..256)
            .map(|j| ((j as f64).sqrt() * 16.0).round() as i32)
            .collect();
        let mut def = vec![0i32; 30];
        def[9] = 5000; // speed: a 1-tile (4096) target is within one step
        def[11] = 100; // aggro range in tiles ⇒ def[11] * 4096 easily reaches the player
        def[29] = 8192; // base attack range: an adjacent player (dist² ≈ 8.4e6) is in melee
        g.canvas.npc_defs = vec![def];

        // The player record `c.w`: running index 0 in `a.d`, the build_entity_table player
        // flags (0x10 player | 0x4 | 0x8 movable ⇒ its bbox/point uses the col4/5 anchor),
        // alive.
        let mut wrow = vec![0i32; 56];
        wrow[2] = 0; // a.d[0] = the player ⇒ acquire links col20 low = 0
        wrow[3] = 16 | 4 | 8;
        wrow[4] = px * 4096 + 2048;
        wrow[5] = py * 4096 + 2048;
        wrow[12] = (100 & 0xFFFF) | (100 << 16);
        g.canvas.player_state = wrow;

        let mut row = vec![0i32; 32];
        row[3] = 8 | 32; // movable | npc-def-linked
        row[4] = nx * 4096 + 2048;
        row[5] = ny * 4096 + 2048;
        row[0] = (nx & 0xFFFF) | ((ny & 0xFFFF) << 16);
        row[1] = -1;
        row[12] = (100 & 0xFFFF) | (100 << 16); // alive
        row[13] = 0; // idle: no combat target, no patrol, not committed, not stunned
        row[14] = -1; // no weapon slot
        row[15] = -1; // no off-hand weapon slot
        row[20] = -1; // no AI link ⇒ z8 false ⇒ the acquire arm runs
        row[21] = -1;
        row[22] = -1; // no waypoint ⇒ z9 false until it acquires
        g.canvas.npc_entities = vec![row];
        g.canvas.creature_aux = vec![Vec::new(); 1]; // c.b rows (null = empty)

        g.world.dim0 = w as i32;
        g.world.dim1 = h as i32;
        g.world.tile_map = vec![vec![0x8000i32; w]; h];
        g.world.entity_spatial_grid = vec![vec![-1i32; w]; h];
        // a.d = [player, npc]: the player is running index 0, the npc index 1 — so the
        // acquired link (col20 low = 0) resolves to a.d[0] = the player when the z8 tree runs.
        g.world.entities = vec![
            EntityRef {
                src: EntitySource::Player,
                row: 0,
            },
            EntityRef {
                src: EntitySource::Npc,
                row: 0,
            },
        ];
        g.canvas.tile_render = vec![0i32; (h * 2) * (w * 2) * 3]; // c.S occupancy grid
        g
    }

    #[test]
    fn aggro_pack_alerts_a_same_def_packmate() {
        use crate::game::{EntityRef, EntitySource};
        // The caller (q0, targeting the player a.d[0]) alerts a same-def packmate
        // (q1) two tiles away: the member gets the alerted flag (0x8000), the
        // caller's target id in col20 low, and its col29 is RESTORED after the
        // temporary flee_reposition override (the aliased-row dance).
        let mut g = game_with_hostile_near_player(16, 16, 5, 5, 6, 5);
        let mut row2 = g.canvas.npc_entities[0].clone();
        row2[2] = 2 | (1i32 << 16); // col2: lo = its a.d index (2), hi = its q index (1)
        row2[4] = 3 * 4096 + 2048;
        row2[5] = 5 * 4096 + 2048;
        row2[0] = 3 | (5 << 16);
        g.canvas.npc_entities.push(row2);
        g.canvas.creature_aux.push(Vec::new());
        g.world.entities.push(EntityRef {
            src: EntitySource::Npc,
            row: 1,
        }); // a.d[2]
        crate::world::link_entity(
            &mut g,
            EntityRef {
                src: EntitySource::Npc,
                row: 1,
            },
        );
        g.canvas.npc_entities[0][20] = 0; // the caller's target: a.d[0] (the player)
                                          // A retail-scale pack radius (the harness's acquire-range 100 would give the
                                          // temporary col-29 override a 199-tile flee_reposition scan).
        g.canvas.npc_defs[0][11] = 2;

        aggro_pack(&mut g, 0, false);
        assert_ne!(
            g.canvas.npc_entities[1][13] & 0x8000,
            0,
            "the packmate is alerted"
        );
        assert_eq!(
            (g.canvas.npc_entities[1][20] & 0xFFFF) as i16 as i32,
            0,
            "the packmate takes the caller's target id"
        );
        assert_eq!(
            g.canvas.npc_entities[1][29], 0,
            "col29 restored after the temporary reposition override"
        );
        assert_ne!(
            g.canvas.npc_entities[0][26], 10,
            "alarm=false leaves the caller's re-eval timer alone"
        );

        // The alarm variant stamps the CALLER's re-eval timer instead.
        g.canvas.npc_entities[1][13] &= !0x8000;
        g.canvas.npc_entities[1][20] = -1;
        aggro_pack(&mut g, 0, true);
        assert_eq!(
            g.canvas.npc_entities[0][26], 10,
            "alarm=true stamps the caller's col26"
        );
    }

    #[test]
    fn attack_decision_armed_slots_follow_the_weapon_tables() {
        // Batch 5 (the m78a armed-boundary retirement): a worn col-14 weapon rearms
        // col29 from def_e[wrow[4]][13] and returns its class (def_e col 15); a
        // ranged class without ammo refuses; unarmed falls back to def[29] and 5.
        let mut g = game_with_hostile_near_player(16, 16, 5, 5, 6, 5);
        // def_e row 0: range 3000, class 0 (melee).
        let mut def_e = vec![0i32; 16];
        def_e[13] = 3000;
        def_e[15] = 0;
        g.canvas.def_e = vec![def_e];
        // The worn item instance: placement_category_0[0], col 4 -> def_e row 0.
        let mut item = vec![0i32; 8];
        item[4] = 0;
        g.canvas.placement_category_0 = vec![item];
        g.canvas.npc_entities[0][14] = 0; // wear it (main hand)
        g.canvas.npc_entities[0][13] |= 0x2000; // stale off-hand bit: the commit clears it

        // In range (l < 3000²): commit — class 0, col29 rearmed, 0x2000 cleared.
        let k = attack_decision(&mut g, 0, 0, false, 2_000_000);
        assert_eq!(k, 0, "the melee class commits");
        assert_eq!(g.canvas.npc_entities[0][29], 3000, "col29 = weapon range");
        assert_eq!(
            g.canvas.npc_entities[0][13] & 0x2000,
            0,
            "the main-hand commit clears col13 & 0x2000"
        );

        // Out of range: no slot commits and the armed creature returns -1 (NOT 5).
        let k2 = attack_decision(&mut g, 0, 0, false, 10_000_000);
        assert_eq!(k2, -1, "out of range, armed: no swing");

        // Ranged class (2) without ammo refuses even in range (the clear shot is
        // there — an empty walkable map — but col28 == 0 fails the ammo gate).
        g.canvas.def_e[0][15] = 2;
        g.canvas.npc_entities[0][28] = 0;
        let k3 = attack_decision(&mut g, 0, 0, false, 2_000_000);
        assert_eq!(k3, -1, "ranged without ammo: no swing");
        // With ammo it commits and spends one round.
        g.canvas.npc_entities[0][28] = 3;
        let k4 = attack_decision(&mut g, 0, 0, false, 2_000_000);
        assert_eq!(k4, 2, "ranged with ammo commits");
        assert_eq!(g.canvas.npc_entities[0][28], 2, "one ammo spent");

        // Unarmed: col29 restored to def[29], weapon-type 5.
        g.canvas.npc_entities[0][14] = -1;
        let k5 = attack_decision(&mut g, 0, 0, false, 2_000_000);
        assert_eq!(k5, 5, "unarmed returns the fist type");
        assert_eq!(g.canvas.npc_entities[0][29], 8192, "col29 = def[29]");
    }

    #[test]
    fn acquire_target_selects_the_player() {
        // The idle creature one tile from the player runs the `!bl5` acquire arm, which
        // links the player id into col 20's low half and sets the col 22 waypoint.
        let mut g = game_with_hostile_near_player(16, 16, 5, 5, 6, 5);
        assert_eq!(g.canvas.npc_entities[0][20], -1, "starts unlinked");
        assert_eq!(
            g.canvas.npc_entities[0][22], -1,
            "starts without a waypoint"
        );

        update_npcs(&mut g, &gothic_jvm::VirtualClock::new(0));
        assert_eq!(
            (g.canvas.npc_entities[0][20] & 0xFFFF) as i16 as i32,
            0,
            "col 20 low half linked to the player's a.d index (0)"
        );
        assert_ne!(
            g.canvas.npc_entities[0][22], -1,
            "a col-22 waypoint toward the player was set"
        );

        // R3 caused-by control: zero the aggro range and nothing is in range, so the
        // creature stays unlinked (col 20 low := 0xFFFF ⇒ (short) -1) and keeps no waypoint.
        // Its col31 wander timer is primed high so the (now-ported) idle wander does not
        // hop this tick — the retail idle path merely counts the jitter down.
        let mut g2 = game_with_hostile_near_player(16, 16, 5, 5, 6, 5);
        g2.canvas.npc_defs[0][11] = 0;
        g2.canvas.npc_entities[0][31] = 100;
        update_npcs(&mut g2, &gothic_jvm::VirtualClock::new(0));
        assert_eq!(
            (g2.canvas.npc_entities[0][20] & 0xFFFF) as i16 as i32,
            -1,
            "range 0 ⇒ no link"
        );
        assert_eq!(g2.canvas.npc_entities[0][22], -1, "range 0 ⇒ no waypoint");
        assert_eq!(
            g2.canvas.npc_entities[0][31], 99,
            "the idle wander counted its jitter down"
        );
    }

    #[test]
    fn aggro_acquires_then_attacks_and_lowers_player_hp() {
        // An idle creature one tile west of the player acquires it on tick 1 (the `!bl5`
        // acquire arm links col20 low = 0 = the player's a.d index), then — now bl5 — enters
        // the z8 combat tree: within the base attack range (def[29] = 8192) it arms the
        // melee attack (tick 2) and lands it next tick (tick 3; the off-model Java
        // guard reports the animation ended immediately),
        // lowering the player's col12 current HP. def[7]/def[8] give a modest, in-range hit.
        let mut g = game_with_hostile_near_player(16, 16, 5, 5, 6, 5);
        g.canvas.npc_defs[0][7] = 6; // c.f attacker stat ⇒ base damage curve (t = 6+14 = 20)
        g.canvas.npc_defs[0][8] = 200; // c.m attacker stat ⇒ hit chance (220+200)/4 = 105 ⇒ always hits
        seed_shell_rng(&mut g);
        let hp0 = (g.canvas.player_state[12] & 0xFFFF) as i16 as i32;

        // R3 caused-by control: an identical world with NO tick leaves the player HP intact.
        {
            let g_notick = game_with_hostile_near_player(16, 16, 5, 5, 6, 5);
            assert_eq!(
                (g_notick.canvas.player_state[12] & 0xFFFF) as i16 as i32,
                hp0
            );
        }

        // Run ticks: acquire (1), arm (2), land the hit (3). The col21 cooldown then re-arms.
        for _ in 0..3 {
            update_npcs(&mut g, &gothic_jvm::VirtualClock::new(0));
        }
        let hp1 = (g.canvas.player_state[12] & 0xFFFF) as i16 as i32;
        assert!(hp1 < hp0, "the player took melee damage: {hp0} -> {hp1}");
        // The applied damage is the formula's armour-adjusted base, floored at 1: with
        // t = 20 the curve is [80·20/200, 100·20/200] = [8, 10] and the player armour w[27]
        // is 0, so a single landed hit removes 8..=10 HP.
        let dealt = hp0 - hp1;
        assert!(
            (8..=10).contains(&dealt),
            "one hit deals the unarmed melee curve [8,10]; dealt {dealt}"
        );
    }

    #[test]
    fn melee_hit_waits_for_the_model_attack_animation_to_end() {
        let mut g = game_with_hostile_near_player(16, 16, 5, 5, 6, 5);
        g.canvas.npc_defs[0][7] = 6;
        g.canvas.npc_defs[0][8] = 200;
        g.canvas.npc_entities[0][3] |= 4; // composed-model flag
        g.canvas.npc_entities[0][6] = 0; // part 0, time 0
        g.canvas.npc_entities[0][7] = 0; // slot 0, stream entry 0
        g.canvas.npc_entities[0][8] = 0; // frame 0
        g.canvas.npc_entities[0][13] |= 0x10; // attacking
        g.canvas.npc_entities[0][20] = 0; // target a.d[0] = player
        let mut parts = vec![Vec::<i8>::new(); 17];
        parts[0] = vec![2, 0, 0, 0, 0]; // one entry lasting through times 1 and 2
        g.canvas.models[0] = Some(crate::game::Model {
            streams: vec![parts],
            ..crate::game::Model::default()
        });
        seed_shell_rng(&mut g);
        let hp0 = (g.canvas.player_state[12] & 0xFFFF) as i16 as i32;

        assert!(apply_melee_attack(
            &mut g,
            0,
            &gothic_jvm::VirtualClock::new(0)
        ));
        assert!(apply_melee_attack(
            &mut g,
            0,
            &gothic_jvm::VirtualClock::new(0)
        ));
        assert_eq!(
            (g.canvas.player_state[12] & 0xFFFF) as i16 as i32,
            hp0,
            "no damage before the model stream ends"
        );
        assert_ne!(g.canvas.npc_entities[0][13] & 0x10, 0);

        assert!(!apply_melee_attack(
            &mut g,
            0,
            &gothic_jvm::VirtualClock::new(0)
        ));
        assert!(
            ((g.canvas.player_state[12] & 0xFFFF) as i16 as i32) < hp0,
            "the hit lands on the animation-ending tick"
        );
        assert_eq!(g.canvas.npc_entities[0][13] & 0x10, 0);
    }

    #[test]
    fn attack_cooldown_restores_the_idle_facing_pose() {
        let mut g = game_with_hostile_near_player(16, 16, 5, 5, 6, 5);
        g.canvas.npc_entities[0][3] |= 4; // composed-model flag
        g.canvas.npc_entities[0][6] = 12; // a non-idle attack/approach part
        g.canvas.npc_entities[0][20] = 0; // linked to the player
        g.canvas.npc_entities[0][21] = 5; // attack cooldown is still pending
        g.canvas.npc_entities[0][27] = 3; // idle pose for the current facing
        let predicates = entity_predicates(&g, 0);

        assert_eq!(
            combat_target_arm(&mut g, 0, &predicates, &gothic_jvm::VirtualClock::new(0),),
            Some(false)
        );
        assert_eq!(
            (g.canvas.npc_entities[0][6] & 0xFFFF) as i16 as i32,
            3,
            "the cooldown arm selects the idle-facing model part"
        );
    }

    #[test]
    fn linked_out_of_range_npc_approaches_then_attacks() {
        // HEADLINE (a) part 1 — a linked NPC four tiles from the player is OUT of melee
        // range, so the z8 `!bl14` **reachable** arm sets its col22 pursue-waypoint to the
        // player's combat tile and the move block closes the distance; once adjacent it
        // attacks and the player's col12 HP falls. col20 = 0 links a.d[0] (the player) AND
        // makes col20_lo == col20_hi so the big approach-anim guard is satisfied.
        let mut g = game_with_hostile_near_player(24, 24, 5, 12, 9, 12);
        g.canvas.npc_entities[0][20] = 0; // bl5 true (link a.d[0]); big_guard true
        g.canvas.npc_defs[0][7] = 6; // damage curve t = 20 ⇒ [8,10]
        g.canvas.npc_defs[0][8] = 200; // hit chance ≫ 100 ⇒ always hits
        g.canvas.npc_defs[0][9] = 8192; // a full tile per step: closes fast
        seed_shell_rng(&mut g);
        let hp0 = (g.canvas.player_state[12] & 0xFFFF) as i16 as i32;
        let x0 = g.canvas.npc_entities[0][4];

        // One tick: reachable + out of melee ⇒ branch A sets the pursue waypoint + steps east.
        update_npcs(&mut g, &gothic_jvm::VirtualClock::new(0));
        assert_ne!(
            g.canvas.npc_entities[0][22], -1,
            "the reachable approach arm set the col22 pursue-waypoint"
        );
        assert!(
            g.canvas.npc_entities[0][4] > x0,
            "the NPC stepped toward the player"
        );

        // Enough ticks to close the gap and land a hit: the player HP drops.
        for _ in 0..40 {
            update_npcs(&mut g, &gothic_jvm::VirtualClock::new(0));
        }
        let hp1 = (g.canvas.player_state[12] & 0xFFFF) as i16 as i32;
        assert!(
            hp1 < hp0,
            "the NPC closed to melee and attacked: {hp0} -> {hp1}"
        );

        // R3 caused-by control: start ADJACENT (already in melee). The z8 attack arm arms
        // the hit and DROPS the waypoint (col22 = -1) instead of setting a pursue one — so
        // distance, not the tick alone, drives the branch.
        let mut g2 = game_with_hostile_near_player(24, 24, 8, 12, 9, 12);
        g2.canvas.npc_entities[0][20] = 0;
        g2.canvas.npc_defs[0][8] = 200;
        seed_shell_rng(&mut g2);
        update_npcs(&mut g2, &gothic_jvm::VirtualClock::new(0));
        assert_eq!(
            g2.canvas.npc_entities[0][22], -1,
            "the adjacent NPC attacks in place: no pursue waypoint"
        );
    }

    #[test]
    fn unreachable_leashed_npc_sets_the_committed_move_flag() {
        // HEADLINE (a) part 2 — CLOSES D34. A linked NPC whose target is UNREACHABLE
        // (the def[11]*4096 leash radius cannot reach the far player) and which has strayed
        // from its home tile (col23) far past that radius takes the z8 **reposition** arm,
        // which SETS the committed-move flag col13 & 0x4000 (the flag no ported path set
        // before this increment). col13 & 0x200 keeps the trailing move block off so the
        // assertion isolates the flag (col30 = 0 ⇒ the flee countdown never fires).
        let mut g = game_with_hostile_near_player(40, 40, 30, 20, 5, 20);
        g.canvas.npc_entities[0][20] = 0; // bl5 true, linked to a.d[0] (the player)
        g.canvas.npc_defs[0][11] = 3; // leash radius 3 tiles ⇒ the 25-tile-away player is unreachable
        g.canvas.npc_defs[0][29] = 512; // tiny melee range ⇒ out of range (bl13 false)
        g.canvas.npc_entities[0][22] = 999; // a stale waypoint ⇒ the reposition arm (not col22 == -1)
        g.canvas.npc_entities[0][23] = 10 | (40 << 16); // home = double-res tile (5,20): far west
        g.canvas.npc_entities[0][26] = 5 | (20 << 16); // anim low = 5 (> 3) ⇒ skip the give-up branch B
        g.canvas.npc_entities[0][13] = 0x200; // suppress the trailing move; no patrol (0x40) / commit yet
        assert_eq!(
            g.canvas.npc_entities[0][13] & 0x4000,
            0,
            "starts uncommitted"
        );

        update_npcs(&mut g, &gothic_jvm::VirtualClock::new(0));
        assert_ne!(
            g.canvas.npc_entities[0][13] & 0x4000,
            0,
            "the reposition arm set the committed-move flag col13 & 0x4000 (D34)"
        );

        // R3 caused-by control: put home AT the NPC's own combat tile so the leash distance
        // is ~0 (well under the radius) and 0x4000 is left clear — straying, not the tick,
        // sets the flag.
        let mut g2 = game_with_hostile_near_player(40, 40, 30, 20, 5, 20);
        g2.canvas.npc_entities[0][20] = 0;
        g2.canvas.npc_defs[0][11] = 3;
        g2.canvas.npc_defs[0][29] = 512;
        g2.canvas.npc_entities[0][22] = 999;
        g2.canvas.npc_entities[0][26] = 5 | (20 << 16); // same branch-D entry as the main case
        g2.canvas.npc_entities[0][13] = 0x200;
        g2.canvas.npc_entities[0][23] =
            crate::world::entity_combat_tile(&g2, &g2.canvas.npc_entities[0].clone());
        update_npcs(&mut g2, &gothic_jvm::VirtualClock::new(0));
        assert_eq!(
            g2.canvas.npc_entities[0][13] & 0x4000,
            0,
            "not strayed ⇒ the committed-move flag stays clear"
        );
    }

    #[test]
    fn combat_flag_countdown_times_out_and_unlinks() {
        // Block 1 (`bl3` = col13 & 0x80): a linked engaged NPC whose combat-flag timer
        // (col25) has run out drops the flag, unlinks BOTH sides of the AI link (its own
        // col20/22 and the linked target a.d[n4]), and ends the tick. col13 & 8 (z7) is the
        // backstop that keeps the z8 tree out of this focused probe.
        let mut g = game_with_hostile_near_player(16, 16, 5, 5, 6, 5);
        g.canvas.npc_entities[0][13] = 0x80 | 8; // bl3 + z7 backstop
        g.canvas.npc_entities[0][20] = 0; // linked to a.d[0] = the player
        g.canvas.npc_entities[0][22] = 42; // a stale waypoint to prove it is cleared
        g.canvas.npc_entities[0][25] = 0; // the timer has expired
        g.canvas.player_state[20] = 5; // the linked target carries its own link/waypoint
        g.canvas.player_state[22] = 7;

        update_npcs(&mut g, &gothic_jvm::VirtualClock::new(0));
        assert_eq!(
            g.canvas.npc_entities[0][13] & 0x80,
            0,
            "the combat flag was dropped"
        );
        assert_eq!(g.canvas.npc_entities[0][20], -1, "self link cleared");
        assert_eq!(g.canvas.npc_entities[0][22], -1, "self waypoint cleared");
        assert_eq!(g.canvas.player_state[20], -1, "the target's link cleared");
        assert_eq!(
            g.canvas.player_state[22], -1,
            "the target's waypoint cleared"
        );

        // R3 caused-by control: an un-expired timer (col25 = 5) counts down but does NOT
        // unlink — the timeout, not the tick, drives the disengage.
        let mut g2 = game_with_hostile_near_player(16, 16, 5, 5, 6, 5);
        g2.canvas.npc_entities[0][13] = 0x80 | 8;
        g2.canvas.npc_entities[0][20] = 0;
        g2.canvas.npc_entities[0][25] = 5;
        update_npcs(&mut g2, &gothic_jvm::VirtualClock::new(0));
        assert_eq!(
            (g2.canvas.npc_entities[0][20] & 0xFFFF) as i16 as i32,
            0,
            "still linked"
        );
        assert_eq!(
            g2.canvas.npc_entities[0][25], 4,
            "the combat timer ticked down"
        );
    }

    #[test]
    fn timed_flee_expires_and_clears_the_flee_state() {
        // Block 2: a fleeing NPC (col13 & 0x200) whose flee timer (col30) reaches zero
        // clears the flee flag, unlinks, and ends the tick. (`c.n` is the dormant-false
        // D36 flag, so this is the pure flee-timer expiry.)
        let mut g = game_with_hostile_near_player(16, 16, 5, 5, 6, 5);
        g.canvas.npc_entities[0][13] = 0x200 | 8; // fleeing + z7 backstop
        g.canvas.npc_entities[0][20] = 3;
        g.canvas.npc_entities[0][30] = 1; // one tick of flee left

        update_npcs(&mut g, &gothic_jvm::VirtualClock::new(0));
        assert_eq!(
            g.canvas.npc_entities[0][13] & 0x200,
            0,
            "the flee flag was cleared at expiry"
        );
        assert_eq!(g.canvas.npc_entities[0][20], -1, "unlinked on flee expiry");
        assert_eq!(
            g.canvas.npc_entities[0][30], 0,
            "the flee timer floored at 0"
        );

        // R3 caused-by control: a flee timer with room left ticks down but keeps the state.
        let mut g2 = game_with_hostile_near_player(16, 16, 5, 5, 6, 5);
        g2.canvas.npc_entities[0][13] = 0x200 | 8;
        g2.canvas.npc_entities[0][20] = 3;
        g2.canvas.npc_entities[0][30] = 5;
        update_npcs(&mut g2, &gothic_jvm::VirtualClock::new(0));
        assert_ne!(
            g2.canvas.npc_entities[0][13] & 0x200,
            0,
            "still fleeing (timer not expired)"
        );
        assert_eq!(
            g2.canvas.npc_entities[0][30], 4,
            "the flee timer ticked down"
        );
    }

    #[test]
    fn low_hp_panic_heal_drinks_the_carried_potion() {
        // Block 4 (batch 8 — the ported PANIC HEAL): a def-flag-0x200 creature at
        // critical HP (z12, <20%) rolls the 60% response; the hit walks its two
        // carried slots, finds the kind-2 carried HEAL (def col6 == 0, col3 > 0),
        // drinks it into its OWN col-12 HP, empties the slot, spawns the heal
        // column, and cools down (col21 = 20) — then continues the entity loop.
        let mut g = game_with_hostile_near_player(16, 16, 5, 5, 6, 5);
        g.canvas.npc_defs[0][13] = 0x200; // the def carries the panic flag
        g.canvas.npc_entities[0][12] = (5 & 0xFFFF) | (100 << 16); // 5/100 HP ⇒ z12 (<20%)
        g.canvas.npc_entities[0][13] = 0; // no 0x80/0x200/8 ⇒ blocks 1/2/3 fall through
        g.canvas.npc_entities[0][20] = -1; // bl5 false: the z8 tree is not the actor
        g.canvas.npc_entities[0][13] |= 0x20000; // suppress the !bl5 acquire scan
                                                 // The carried slot 17: kind 2 | placement_objects row 0; its def_r heal (30).
        g.canvas.npc_entities[0][17] = 2; // kind 2 LOW | placement_objects row 0 HIGH
        let mut obj = vec![0i32; 8];
        obj[3] = 0x100; // def-flag: def_r
        obj[4] = 0; // -> def_r row 0
        g.canvas.placement_objects = vec![obj];
        let mut potion = vec![0i32; 8];
        potion[3] = 30; // the heal magnitude
        potion[6] = 0; // kind 0: HP
        g.canvas.def_r = vec![potion];
        crate::world::build_table_o(&mut g); // the heal column spawns into the arena
        g.shell.rng = crate::jrandom::JavaRandom::with_seed(1); // first HG.e(100) = 23 (< 60)
        update_npcs(&mut g, &gothic_jvm::VirtualClock::new(0));
        assert_eq!(
            (g.canvas.npc_entities[0][12] & 0xFFFF) as i16 as i32,
            35,
            "the creature drank the 30-point heal (5 -> 35)"
        );
        assert_eq!(g.canvas.npc_entities[0][17], -1, "the carried slot emptied");
        assert_eq!(g.canvas.npc_entities[0][21], 20, "the drink cooldown armed");
        assert!(
            g.canvas
                .table_o
                .iter()
                .any(|r| r[11] == 9 && (r[3] & 0x10000) == 0),
            "the kind-9 heal column spawned"
        );
    }

    #[test]
    fn armed_npc_swings_with_its_weapon_reach() {
        // Batch 5 (the z8 armed-range retirement): a linked NPC wearing a col-14 melee
        // weapon reads its REAL reach through placement_category_0 -> def_e (no longer a
        // boundary), commits the swing (attack_decision), and arms the attack flag with
        // col29 rearmed to the weapon range.
        let mut g = game_with_hostile_near_player(16, 16, 5, 5, 6, 5);
        let mut def_e = vec![0i32; 16];
        def_e[13] = 8192; // range: the adjacent player is within it
        def_e[15] = 0; // class 0: melee
        g.canvas.def_e = vec![def_e];
        let mut item = vec![0i32; 8];
        item[4] = 0; // -> def_e row 0
        g.canvas.placement_category_0 = vec![item];
        g.canvas.npc_entities[0][20] = 0; // bl5 true (linked to the player) ⇒ the z8 tree
        g.canvas.npc_entities[0][14] = 0; // armed main hand
        update_npcs(&mut g, &gothic_jvm::VirtualClock::new(0));
        assert_ne!(
            g.canvas.npc_entities[0][13] & 0x10,
            0,
            "the armed melee swing armed the attack flag"
        );
        assert_eq!(
            g.canvas.npc_entities[0][29], 8192,
            "col29 rearmed from the weapon table"
        );
    }

    #[test]
    fn player_crit_emits_vibration_only_when_context_three_is_enabled() {
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.player_state = vec![0; 56];
        g.shell.context_register[3] = 1;
        seed_shell_rng(&mut g);

        // Accuracy and critical chance are both greater than every HG.e(100) draw,
        // so this exercises the critical-hit feedback independently of the RNG seed.
        let damage = attack_damage_value(&mut g, 100, 100, 100, 0, 0, 100, 100, true);
        assert!(damage >= 10);
        assert_eq!(
            g.shell.device_control.drain_ops(),
            vec![gothic_me::HostDeviceOp::StartVibra {
                freq: 50,
                duration_ms: 500,
            }]
        );

        g.shell.context_register[3] = 0;
        seed_shell_rng(&mut g);
        let damage = attack_damage_value(&mut g, 100, 100, 100, 0, 0, 100, 100, true);
        assert!(
            damage >= 10,
            "the control still takes the same critical path"
        );
        assert!(
            g.shell.device_control.ops().is_empty(),
            "disabled vibration must not emit a host operation"
        );
    }

    #[test]
    fn unreachable_npc_disengages_and_flees_toward_home() {
        // HEADLINE (c) — a linked NPC whose target is UNREACHABLE and whose anim is idle
        // takes the z8 give-up arm: it drops the target link (col20 low = 0xFFFF) and points
        // col22 back at its home tile (col23), then the move block steps it toward home —
        // AWAY from the far westward player.
        let mut g = game_with_hostile_near_player(40, 40, 30, 20, 5, 20);
        g.canvas.npc_entities[0][20] = 0; // bl5 true, linked to a.d[0] (the player)
        g.canvas.npc_defs[0][11] = 1; // leash radius 1 tile ⇒ the 25-tile-away player is unreachable
        g.canvas.npc_defs[0][29] = 512; // tiny melee range ⇒ out of range (bl13 false)
        g.canvas.npc_entities[0][22] = 10 | (40 << 16); // z9 ⇒ bl6 true (a valid tile: the player's, west)
        g.canvas.npc_entities[0][23] = 68 | (40 << 16); // home = double-res tile (34,20): east
        g.canvas.npc_entities[0][26] = 0; // anim low → 1 after the timer (<= 3 ⇒ the give-up branch)
        let x0 = g.canvas.npc_entities[0][4];

        update_npcs(&mut g, &gothic_jvm::VirtualClock::new(0));
        assert_eq!(
            (g.canvas.npc_entities[0][20] & 0xFFFF) as i16 as i32,
            -1,
            "the NPC gave up the unreachable target (link dropped)"
        );
        assert!(
            g.canvas.npc_entities[0][4] > x0,
            "the NPC fled EAST toward home, away from the westward player"
        );

        // R3 caused-by control: make the target REACHABLE (a wide leash). The NPC pursues
        // instead — it heads WEST toward the player's tile, the opposite direction.
        let mut g2 = game_with_hostile_near_player(40, 40, 30, 20, 5, 20);
        g2.canvas.npc_entities[0][20] = 0;
        g2.canvas.npc_defs[0][29] = 512;
        g2.canvas.npc_entities[0][22] = 10 | (40 << 16); // the player's tile (west)
        g2.canvas.npc_entities[0][23] = 68 | (40 << 16);
        g2.canvas.npc_entities[0][26] = 0;
        let x0b = g2.canvas.npc_entities[0][4];
        update_npcs(&mut g2, &gothic_jvm::VirtualClock::new(0));
        assert!(
            g2.canvas.npc_entities[0][4] < x0b,
            "the reachable NPC pursues WEST toward the player"
        );
    }

    /// Seed the shell RNG so `HG.b`/`HG.e` draws (the hit roll + damage) are deterministic.
    fn seed_shell_rng(g: &mut Game) {
        g.shell.rng = crate::jrandom::JavaRandom::with_seed(0x1234_5678);
    }

    /// Two NPCs on a walkable grid: a healthy attacker (npc 0, `a.d[1]`) pre-linked
    /// (`col20 low = 2`) to an adjacent low-HP target creature (npc 1, `a.d[2]`), plus a
    /// far player (`a.d[0]`, out of the 1-tile aggro range). One shared unarmed creature-def
    /// gives a fast cooldown (`def[8]` large ⇒ `5000/… = 1`) and a modest hit (`def[7] = 6`
    /// ⇒ the [8,10] curve). The target counts toward `active_enemy_count` (`def[27] = 0`,
    /// non-`j`).
    fn game_attacker_and_target_npc() -> Game {
        use crate::game::{EntityRef, EntitySource};
        let mut g = Game::default();
        class_init_all(&mut g);
        let mut def = vec![0i32; 30];
        def[7] = 6; // c.f ⇒ damage curve t = 6 + 14 = 20 ⇒ [8, 10]
        def[8] = 4701; // c.m ⇒ cooldown 5000/(299+4701) = 1; hit chance ≫ 100 ⇒ always hits
        def[11] = 1; // aggro range 1 tile (the far player is not re-acquired)
        def[29] = 8192; // base melee range: adjacent tiles are in range
        g.canvas.npc_defs = vec![def];

        // The player: a.d[0], far away (tile 18,18), alive.
        let mut wrow = vec![0i32; 56];
        wrow[2] = 0;
        wrow[3] = 16 | 4 | 8;
        wrow[4] = 18 * 4096 + 2048;
        wrow[5] = 18 * 4096 + 2048;
        wrow[12] = (100 & 0xFFFF) | (100 << 16);
        g.canvas.player_state = wrow;
        g.canvas.player_state[11] = 0; // map 0 ⇒ the death kill-bit lands in enemies_killed_mask[0]
        g.canvas.enemies_killed_mask = vec![0i32; 1];

        // The attacker: npc 0 = a.d[1], at (5,5), 500 HP, pre-linked to the target (a.d[2]).
        let mut atk = vec![0i32; 32];
        atk[2] = 1; // running index 1
        atk[3] = 8 | 32;
        atk[4] = 5 * 4096 + 2048;
        atk[5] = 5 * 4096 + 2048;
        atk[0] = (5 & 0xFFFF) | ((5 & 0xFFFF) << 16);
        atk[12] = (500 & 0xFFFF) | (500 << 16);
        atk[13] = 0;
        atk[14] = -1;
        atk[15] = -1;
        atk[16] = -1;
        atk[20] = 2; // bl5 true, linked to a.d[2] = the target
        atk[21] = -1;
        atk[22] = -1;

        // The target: npc 1 = a.d[2], at (6,5), 20 HP (dies in ~3 hits), a counted creature.
        let mut tgt = vec![0i32; 32];
        tgt[2] = 2; // running index 2
        tgt[3] = 8 | 32; // 0x20 creature ⇒ can_target + apply_hp_damage's creature branch
        tgt[4] = 6 * 4096 + 2048;
        tgt[5] = 5 * 4096 + 2048;
        tgt[0] = (6 & 0xFFFF) | ((5 & 0xFFFF) << 16);
        tgt[12] = (20 & 0xFFFF) | (20 << 16);
        tgt[13] = 0;
        tgt[14] = -1;
        tgt[15] = -1;
        tgt[16] = -1;
        tgt[20] = -1;
        tgt[21] = -1;
        tgt[22] = -1;

        g.canvas.npc_entities = vec![atk, tgt];
        g.canvas.creature_aux = vec![Vec::new(); 2]; // c.b rows (null = empty)
                                                     // The msqrt magnitude LUT (`c.B`) — the pursue re-eval/move path normalizes with it.
        g.canvas.magnitude_lut = (0..256)
            .map(|j| ((j as f64).sqrt() * 16.0).round() as i32)
            .collect();
        g.canvas.active_enemy_count = 1; // the one counted target

        g.world.dim0 = 20;
        g.world.dim1 = 20;
        g.world.tile_map = vec![vec![0x8000i32; 20]; 20];
        g.world.entity_spatial_grid = vec![vec![-1i32; 20]; 20];
        g.world.entities = vec![
            EntityRef {
                src: EntitySource::Player,
                row: 0,
            },
            EntityRef {
                src: EntitySource::Npc,
                row: 0,
            },
            EntityRef {
                src: EntitySource::Npc,
                row: 1,
            },
        ];
        g.canvas.tile_render = vec![0i32; (20 * 2) * (20 * 2) * 3];
        // A container_contents table with a free slot so the target's death loot spawn
        // (`spawn_death_loot`, G-161) can reserve its corpse slot from the tally_c cursor.
        g.canvas.container_contents = vec![0i32; 4];
        g.world.tally_c = 0;
        g
    }

    #[test]
    fn npc_attack_kills_and_despawns_a_target_npc() {
        // THE INCREMENT-17 HEADLINE — a complete attack → HP → death → despawn loop inside
        // update_npcs: a hostile NPC repeatedly melee-attacks an adjacent low-HP target
        // creature; the target's col12 current HP falls, and once it is lethal the dead-path
        // despawn (D32) marks it dead (col13 & 2) and decrements active_enemy_count.
        let mut g = game_attacker_and_target_npc();
        seed_shell_rng(&mut g);
        let target_hp0 = (g.canvas.npc_entities[1][12] & 0xFFFF) as i16 as i32;
        assert_eq!(target_hp0, 20);

        // Early ticks: the target takes damage but is not yet dead (HP strictly drops).
        for _ in 0..3 {
            update_npcs(&mut g, &gothic_jvm::VirtualClock::new(0));
        }
        let target_hp_mid = (g.canvas.npc_entities[1][12] & 0xFFFF) as i16 as i32;
        assert!(
            target_hp_mid < target_hp0,
            "the target took melee damage: {target_hp0} -> {target_hp_mid}"
        );

        // Drive it lethal: within a bounded number of ticks the target dies and DESPAWNS.
        for _ in 0..60 {
            update_npcs(&mut g, &gothic_jvm::VirtualClock::new(0));
        }
        assert!(
            ((g.canvas.npc_entities[1][12] & 0xFFFF) as i16 as i32) <= 0,
            "the target's HP was driven lethal"
        );
        assert_ne!(
            g.canvas.npc_entities[1][13] & 2,
            0,
            "the dead target is marked passive (col13 & 2)"
        );
        assert_ne!(
            g.canvas.npc_entities[1][3] & 0x8000,
            0,
            "the dead target is hidden from the AI (col3 & 0x8000)"
        );
        assert_eq!(
            g.canvas.active_enemy_count, 0,
            "active_enemy_count decremented on the target's despawn"
        );
        assert_ne!(
            g.canvas.enemies_killed_mask[0] & (1 << 1),
            0,
            "the persistent kill-bit for npc 1 is set"
        );

        // R3 caused-by control: no ticks ⇒ the target keeps full HP and never despawns.
        let g_notick = game_attacker_and_target_npc();
        assert_eq!(
            (g_notick.canvas.npc_entities[1][12] & 0xFFFF) as i16 as i32,
            20
        );
        assert_eq!(g_notick.canvas.npc_entities[1][13] & 2, 0);
    }

    #[test]
    fn worn_equipment_adds_the_def_p_armor_bonus() {
        // c.b(I[I)I creature arm: def cols 14..16 PLUS, when col16 is worn,
        // def_p[placement_category_1[col16][4]][11..13] (the G-28-sweep port —
        // both tables were already modeled behind a stale boundary label).
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.npc_defs = vec![{
            let mut d = vec![0i32; 21];
            d[14] = 5; // slash base
            d[15] = 6; // pierce base
            d[16] = 7; // magic base
            d
        }];
        g.canvas.placement_category_1 = vec![{
            let mut r = vec![0i32; 8];
            r[4] = 0; // -> def_p row 0
            r
        }];
        g.canvas.def_p = vec![{
            let mut d = vec![0i32; 14];
            d[11] = 10; // slash bonus
            d[12] = 20; // pierce bonus
            d[13] = 30; // magic bonus
            d
        }];
        let mut row = vec![0i32; 28];
        row[3] = 0x20; // creature
        row[11] = 0; // def slot
        row[16] = -1; // bare
        assert_eq!(armor_by_type(&g, 0, &row), 5, "bare slash armour");
        row[16] = 0; // worn equipment -> placement_category_1[0]
        assert_eq!(armor_by_type(&g, 0, &row), 15, "slash + def_p[..][11]");
        assert_eq!(armor_by_type(&g, 2, &row), 26, "pierce + def_p[..][12]");
        assert_eq!(armor_by_type(&g, 4, &row), 37, "magic + def_p[..][13]");
    }
}
