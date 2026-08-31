# Reviewed naming — the baseline's Java (Phase 2)

The user chose **decompile + reviewed naming**: there is no separately buildable
named-Java app. The authority is the machine-checked ledger
`java/reconstruction/symbols.toml` (obfuscated `class.member` → semantic name,
each with evidence + confidence). This doc summarizes it and gives the
transliteration order. Naming is assigned from **shape and behavior, never the
obfuscated letter** (rulebook R10); every named member is verified to be a real
`(obf, descriptor)` pair in the baseline bytecode by
`tools/java/validate_symbols.py`.

Evidence base: the jadx + cfr decompile in git-ignored
`_reference/decompiled/handygames_en_v10/` (regenerate with `just decompile`),
cross-checked against `javap`. The arithmetic each method must reproduce is
pinned separately from the class bytes in `_reference/numeric-shapes.json`
(rulebook R8; `tools/java/validate_numeric_shape.py`).

## Class roles

| Obf. | Semantic | Role (evidence) |
| ---- | -------- | --------------- |
| `HG` | **GameShell** | MIDlet application shell: lifecycle, RMS save/load, the MMAPI **sound engine**, `.lng` **localization**, and the **HUD/menu/dialogue** presentation layer. (`extends MIDlet`, `CommandListener`+`PlayerListener`; the JAD `MIDlet-1` names it.) It is far more than a shell — the player-facing chrome and audio live here. |
| `c`  | **GameCanvas** | The engine: `FullCanvas` **game loop** (~110 ms tick), **state machine**, tile/sprite/**model renderer**, key **input**, entity + **AI** + combat sim, and save-payload serialization. The ~151 KB core. (`extends FullCanvas implements Runnable`.) |
| `a`  | **World** | World/level **data-pack loader** (reads the extension-less `"d"` pack), the **entity + item model**, and combat/interaction math. Owns the master entity table and tile map. (No lcdui/media/rms; pure logic.) |
| `b`  | **LevelLoadTask** | One-shot `Runnable` worker that loads a map off the paint thread (or runs one deferred canvas op) and reports a 0→100 progress percentage. Byte-shape identical across every official build. |
| `d`  | **BackgroundTicker** | `Thread` that every ~110 ms fires due sound expiries, drains the queued sound commands, and services the audio pause. |

**Evidence correction to the Phase-1 CLASS_MAP guess:** `a` is *not* the “`.mdl`
interpreter”. `a` parses the `"d"` world pack; the `.mdl` model reader is
`c.load_model` (`c.c:(I)V`), consumer of the format lane-b is reversing. The
CLASS_MAP’s “pure data/model logic, no J2ME API” holds (it reaches resources only
through the classloader).

## Naming coverage

Verified by `validate_symbols.py` (all resolve to real bytecode members):

| Class | Fields named / total | Methods named / total | Method confidence (high/med/low) |
| ----- | -------------------: | --------------------: | -------------------------------- |
| `HG`  | 52 / 89  | 62 / 101 | 48 / 14 / 0 |
| `c`   | 62 / 249 | 93 / 305 | 63 / 25 / 5 |
| `a`   | 8 / 81   | 38 / 99  | 13 / 21 / 4 |
| `b`   | 8 / 8    | 3 / 5    | 3 / 0 / 0   (only `<init>`/`<clinit>` unnamed) |
| `d`   | 5 / 5    | 3 / 5    | 3 / 0 / 0   (only `<init>`/`<clinit>` unnamed) |
| **Σ** | **135 / 432** | **199 / 515** | **130 / 60 / 9** |

The per-class breakdown above is a running summary and lags behind the authoritative
ledger; `validate_symbols.py --check` reports the current total (**417** named
members through increment 12) and is the source of truth.

Fully named: the whole MIDlet **lifecycle**, **save/load** (RMS + int-array
serialization), **localization** (`{MAIN, DIALOGUE_INITRIA, DIALOGUE_KHORINIS,
DIALOGUE_MISC, QUESTS}`, the load policy `{1,2,2,2,2}`, the `.lng` decoder, the
`TEXT_BREAK_CHARS` glyph array), the **sound engine**, `c`’s **loop / paint /
input / state / loaders / save**, `a`’s **loader + level-build + model surface**,
and all of `b`/`d`.

## Recommended transliteration order

Port bottom-up so a callee is always already ported; consult
`_reference/numeric-shapes.json` (R8) and `symbols.toml` before each method.

1. **HG leaf primitives** — `random_in_range/below/nonnegative`,
   `open_resource_stream`; then **RMS save/load**
   (`save_slot_openable`, `read/write_save_record`, `begin/flush/read` buffers,
   `read_int_array`, `write_int_array`); then **localization**
   (`load_language_descriptor`, `select_language`, `refresh_language_tables`,
   `load_language_table`, `decode_lng_string`, `localized_text`). Few cross-class
   deps; unblocks everything.
2. **HG sound engine** (`build_sound_bank`, `init_audio`,
   `allocate_audio_player`, `start_sound`, `stop_player`, `request_sound`,
   `channel_for_sound`, `sound_state`, `pause/resume_all_sounds`), then the tiny
   **`b`** and **`d`** (they only call into it and into `a`’s loader).
3. **`a` — World** — `load_map`, `read_map_section`,
   `read_packed_int_table` (an R8 per-operand-widening site — port straight from
   the numeric shape), the `"d"`-pack section parsers, `build_entity_table`,
   `build_level`, `entity_display_name`, `entity_value`.
4. **`c` in evidence-grouped chunks:** (a) state + loop skeleton
   (`set_state`/`enter_state`/`update_by_state`/`main_loop`/`paint`/
   `render_frame`); (b) input (`keyPressed`/`keyReleased`/`process_key_edges`/
   `is_action`); (c) loaders (`load_master_data`, `alloc_core_arrays`,
   `init_sprite_atlas`, `load_sprite_frame`, `load_model`, `load_flagged_sprites`);
   (d) rendering (`render_world`, `render_tile`, `render_model`,
   `blit_tile_buffer`, `scroll_tile_cache`, `draw_string_clipped`); (e) world sim
   (`update_player`, `update_camera`, `update_projectiles`, `update_particles`,
   `update_spells`, `run_scripts`); (f) **last, the biggest chunks**:
   `update_npcs` (the ~6k-line AI switch) and `run_script_action` (the script
   interpreter), plus combat math + entity accessors.

## Open naming questions

- **`a`’s `"d"`-pack parsers are now named** (Phase-3 increment 3): the nine
  header section parsers (`read_entity_defs` + `read_def_r/c/e/p/h/u/g` +
  `read_sprite_defs`) and the ten placement sub-parsers (`read_placement_tables`
  and `read_placement_creatures/objects/items/category/exits/markers/triggers/
  blobs`). **Increment 8:** six placement sub-parsers are ported and their target
  `c.*` table identities pinned by descriptor (`trigger_table` `c.t:[[I`,
  `placement_blobs` `c.b:[[B`, `placement_objects` `c.l:[[I`, `placement_items`
  `c.d:[[I`, `placement_markers` `c.f:[[I`, `creature_aux` `c.b:[[I`; creatures
  reuse `npc_entities` `c.q`), plus the helper `creature_init` (`c.c:(I)I`) and
  the clear helper `clear_placement_table` (`c.a:([[I)V`). **Increment 9:** the
  last two sub-parsers landed — `read_placement_category` (`a.a:(DIS,I)V`) and
  `read_placement_exits` (`a.h`) — so `read_placement_tables` (`a.b`) is wired and
  the whole placement body is consumed byte-exactly (D16 retired). Their target
  tables are named: `placement_category_0/1/2` (`c.i`/`c.n`/`c.f121y`, resolved by
  descriptor against `level_bitmask_n` `c.n:[I` and the new bool `world_flag_n`
  `c.n:Z`) and `placement_exits` (`c.f118x`). New helpers: `entity_descriptor`
  (`c.a:([I)[I`, its flag-bit def dispatch resolved), `roll_placement_loot`
  (`a.c:([I)V` = m49c) → `combat_roll` (`a.b:([IIIII)I`, the `def_g` loot roll),
  `apply_placement_category_def` (`a.a:(IZ[I)V`), and `random_door_mask`
  (`c.h:(I)I` = m114h). **Increment 10:** the level-build driver is ported —
  `build_entity_table` (`a.o`) assembles the master entity table `entities` (`a.d`,
  now an `EntityRef` view over the placement tables, R4) and registers each entity
  into the `entity_spatial_grid` (`a.f59a`) via `combat_position` (`a.b:([I)I`),
  `entity_point` (`a.c:([I[I)V`), `place_entity` (`a.a:([III)V`) and `link_entity`
  (`a.a:([I)V`); `alloc_entity_spatial_grid` (`a.f`) allocates the grid; `build_level`
  (`a.c:(II)V`) and `load_map` (`a.c:(III)V`) drive it. New target tables:
  `table_j`/`table_o`/`table_v` (`c.j`/`c.o`/`c.f244v`, appended empty on the
  New-Game path) and `tile_render` (`c.S:[I`, distinct from the method `c.S:()V`).
  Boundaries remaining: the `c.S` occupancy stamp `register_in_occupancy_grid`
  (`c.b:([IZ)V`, faithful `S==null` early-return + boundary), `unlink_entity`
  (`a.b:([I)V` = m34b, re-registration/AI), the ~20 `c.*` `build_level` builders,
  `load_map`’s `a.a`/`a.q` resets, and the procedural generator — increment 11+.
  **Increment 11:** New-Game → world is now runtime-live. New `c` methods named —
  `register_in_occupancy_grid` (`c.b:([IZ)V`) and its helper `occupancy_tile`
  (`c.b:([I)I`, the occupancy anchor tile); the `build_level` terrain builders
  `build_vertical_runs` (`c.V`, the tile vertical-run/occlusion pass over `a.b`),
  `alloc_camera_tile_buffer` (`c.K`, the camera tile-cache — collapsed D28, then
  REALIZED in increment 19), `build_table_j` (`c.n`, distinct from the FIELD `c.n`), `build_table_o`
  (`c.T`), `build_table_v` (`c.j`, distinct from the FIELD `c.j`). The `load_map`
  resets `a.a`/`a.q` and the sub-clears `c.F`/`c.W`/`c.G`/`c.o`/`a.i`/`a.e` are ported
  (Rust helpers `reset_world_nav_caches`/`reset_level_tables`/`reset_sprite_caches`/
  `prefetch_dialogue_texts` (originally misnamed/collapsed as `rebuild_blob_events`,
  now restored by G-198)/`load_map_read_and_build`; the remaining unmodeled
  render/nav caches collapse, D28). Increment 12 ported `unlink_entity` (`a.b:([I)V`) and collapsed
  `finish_build_level` + `load_map_enqueue` (the enqueues `c.a:(IIIIIZ)Z`) to no-ops
  (D29) so the load COMPLETES. Surviving boundaries: `load_map_enter_loading_state`
  (`c.m133e`), the `c.a:(IIIIIZ)Z` trigger-fire sim proper (`f201k`/`c.m101g`), and
  the procedural generator — increment 13+. Increment 12 also ported the gameplay
  tick + player movement: `c.Y` case-6 mapping, `player_move_tick` (`c.Z`), and the
  class-`a` collision move chain (`move_entity`/`axis_move`/`scan_entities`/
  `edge_slide` + `entity_bbox`/`bbox_center`/`bbox_intersect`, `tile_walkable`), with
  `update_npcs` (`c.w`), the script/dialogue interpreter, and combat as boundaries.
  **Increment 13** began `update_npcs` (`c.w`, order 4f): the per-entity iteration +
  guard skeleton (over `npc_entities`, guarded by `handle_entity_death` `c.c:(I)Z` —
  a NEW name, the alive/death check, distinct from `creature_init` `c.c:(I)I`) and one
  behavior slice — the per-entity AI timer advance (col-21 countdown + col-26 packed
  animation timer). The deep flag-gated behavior tree is a counted boundary; the
  `handle_entity_death` dead-despawn path (which drives `active_enemy_count`) is a
  should-panic boundary — both increment 14.
  **Increment 14** restored the per-iteration predicate block (D31) and ported the
  first behavior arm. New names in `symbols.toml`: `entity_def_type_is_hostile`
  (`c.j:(I)Z`, the counted-enemy def-type test `!j` gates `active_enemy_count`),
  `move_toward_target` (`c.m77e:(I)V`, the straight-line move-toward-target arm),
  `los_clear` (`a.a:(IIIII[IZ)I`, the path-clearance raycast), `segment_clip`
  (`a.a:(IIII[I[I)Z`, the segment-vs-AABB clip), and `dist_sq` (`c.a:([I[I)J`,
  squared distance). The predicate block itself is `entity_predicates`
  (`EntityPredicates`, a faithful decomposition of `c.w`'s `zJ`/`z6..z14`). The move
  arm's far normalize-step, the `col13 & 64` patrol path (`f123b`), the pathfinding
  divert (`c.m80g`), the facing (`c.m87b`)/walk-anim (`c.m95f`), and the reached-
  target trigger are increment-15 boundaries; the aggro/target-acquire arm that SETS
  the committed-move state (which routes to `move_toward_target`) stays deferred.
  **Increment 15** ported the aggro/target-**acquisition** arm (D33 closed — a
  creature acquires the player and pursues). New names in `symbols.toml`:
  `acquire_target` (`c.b:(IZ)V`, the target-selection scan that stores the col-22
  waypoint + col-20 AI link), `can_target` (`c.a:(I[I)Z`, the target-eligibility test
  `a(i6, a.d[link])`), and `entity_combat_tile` (`c.b:([I)I`, the double-resolution
  waypoint anchor — distinct from `combat_position` `a.b:([I)I`, which is `>> 12`
  single-resolution). The move arm's real gate is `z9 && (col13 & 0x200) == 0` (the
  committed-move flag `col13 & 0x4000` gates only the deferred inner re-eval, not the
  move — superseding increment 14's narrowed `z9 && col13 & 0x4000` routing, whose
  narrowing was the old D33). Field resolutions confirmed against `c.b(IZ)`/`c.a(I[I)`:
  a non-hostile creature (`!j`, def col 27 ∉ {6..9}) targets the **player**; a hostile
  one sweeps for `!j` creatures — so the arm that makes an idle creature engage the
  protagonist is the player scan. `col 20` low half = the AI-link id (`0xFFFF` = none,
  the `z8` gate); `col 22` = the double-resolution tile waypoint. The `z8` target/combat
  tree (which reaches combat `c.m`/`c.a(IIZ)`, facing `c.f`, the reachability probe
  `a.a([I[II)Z`), the inner `(col13 & 0x4000)==0` re-eval (`c.b(I)` = `m81b` over the
  unmodeled `f123b`/occupancy `S`), the idle-wander, the trailing anim advance
  (`c.a([IZ)Z`), and the weapon-range `k(i[col14])` are increment-16 boundaries; combat
  is not ported (R10). The `c.e:()V` spawn-init (D29) that sets `col20/col22 = -1`
  remains a collapsed-build boundary — the live loop over a whole real map depends on it.
  **Increment 16** completed the NPC pursuit over real maps (before combat). New names in
  `symbols.toml`: `init_entities_after_load` (`c.e:()V`, jadx `m75e`, the D29 spawn-init —
  now RESOLVED for the init columns: `col20/col22/col16/col21 = -1`, `col26 = 0x150000`,
  `col31 = HG.b(20,50)`, `col29 = def[29]`, `col23 = entity_combat_tile`, the killed-spawn
  quest logic, and the `active_enemy_count`/`c.f129e` tally; the per-creature model/
  equipment/anim tail is collapsed extending D29); `pathfind_divert` (`c.g:(I)Z`, jadx
  `m80g`, the A* detour), `flee_reposition` (`c.f:(I)Z`, jadx `m79f`), `facing`
  (`c.b:(II)I`, jadx `m87b`), `iabs` (`c.a:(I)I`, jadx `m57a`), `vec_magnitude`
  (`c.r:([I)I`), `normalize_vec` (`c.a:([I[I)V`, jadx `m56a`), `normalize_step`
  (`c.a:([II[I)V`), `can_occupy_tile` (`c.a:(IIIIZZ)Z`), `set_anim` (`c.f:([II)V`, jadx
  `m95f`), `anim_frame` (`c.p:([I)I`), `write_node` (`c.a:(IIIIIIII)V`), `mark_node`
  (`c.e:(III)V`), and `node_parent` (`a.b:(II)I`). `move_toward_target`'s FAR normalize-step
  and the `c.m80g` A* are now ported: a distant target is pursued over multiple tiles, and a
  blocked path diverts to the A* (clean give-ups ported; the `m81b` SUCCESS path-commit +
  the `f123b` patrol build and the trigger-14 give-ups are increment-17 boundaries). Field
  resolutions: `col 27` holds the packed facing (hi = `facing`, low latched); `col 29` = the
  base attack range (`def[29]`) until an armed creature's weapon overrides it (collapsed);
  `col 31` = a per-entity jitter; `c.S[+0/+1/+2]` per node hold the A* f|g / h|state /
  parent. The `z8` combat/target tree, the despawn (D32), and the model/equipment tail stay
  boundaries — combat is increment 17.
- **`c`/`a` z8 combat + despawn transliterated** (increment 17): the `z8` in-range MELEE
  attack and the dead-path despawn. New names accepted into `symbols.toml`:
  `attack_decision` (`c.a:(IIZ)I`, jadx `m78a` — arms the attack; unarmed returns type 5),
  `apply_melee_attack` (`c.m:(I)Z` — the per-tick contact application, gated by the
  attacking flag `col13 & 0x10`), `compute_and_apply_damage` (`c.a:([I[I[I)I` — the melee
  damage method; returns the cooldown), `apply_hp_damage` (`c.a:(I[I[I)Z` — subtracts from
  the target's `col12` HP, returns died), the attacker-stat reads `attacker_attack_stat1/2/3`
  (`c.f/m/i:([I)I`), `offense_by_type` (`c.a:(I[I)I`), `armor_by_type` (`c.b:(I[I)I`),
  `attack_cooldown` (`c.b:(III)I`), `hit_roll` (`c.a:(II)Z`), `hit_chance` (`c.c:(II)I`), and
  `reachable_within` (`a.a:([I[II)Z` — the expanded-bbox reach probe). Pre-existing entries
  confirmed to HIGH by the port: `roll_melee_damage` (`c.a:(IIIIIIIZ)I`), `damage_min`
  (`c.a:(III)I`) and `damage_max` (`c.c:(III)I`) (the `(n+n2+2·n3)·{80,100}/200` curves);
  `facing` (`c.b:(II)I`) and `iabs` (`c.a:(I)I`) reused. `handle_entity_death` (`c.c:(I)Z`,
  D32) despawn ported — the alive fast-path plus the dead one-time despawn (mark dead
  `col13 & 2` + hidden `col3 & 0x8000`, occupancy re-stamp, the `enemies_killed_mask` kill-bit,
  and the `active_enemy_count` (`c.f129e`) decrement); loot (`m82a`)/sounds/triggers collapsed.
  New deviation **D35**: the sprite attack-anim step (`c.a:([IZ)Z`) is collapsed to "connects
  immediately" (the anim table is unmodeled), so a hit lands the tick after it is armed.
  Field resolutions: `col 12` packs `(cur|max)` HP as signed shorts (damage narrows through
  `i2s`); `col 20` low = the target's `a.d` link index, high = set by `attack_decision`.
  Boundaries: armed/ranged/projectile attacks (`col14/col15 >= 0`), the `z8`
  approach/give-up/`0x4000`-reposition arm (D34 still open — the committed-move flag is set
  there, NOT by the attack decision), player-attacker bonuses/crit/XP, and worn-equipment armour.
- **`c` z8 approach/reposition + pre-z8 flee blocks transliterated** (increment 18): the rest
  of the `z8` combat arm and the pre-z8 flag blocks of `c.w`. No new obfuscated members named
  (the work extends `update_npcs`/`c.w`); `world_flag_n` (`c.n:Z`) refined to MEDIUM with its
  concrete read site (the flee countdown, CFR 4800/4803). The `!bl14` chain (CFR 4906–4980) is
  ported: the `a.a` reach probe then reachable-pursue / give-up-return-home / head-for-target /
  **leash-and-commit** — the last SETS `col13 & 0x4000` (**D34 RESOLVED**). Pre-z8: block 1
  (`bl3` = `col13 & 0x80`) the combat-flag `col25` countdown + two-sided unlink (the link cast
  `(short)(col20 & 0xFFFF)` restored from jadx 5089; CFR dropped it); block 2 the `col30`
  timed-flee (`col13 & 0x200`) expiry; block 4's low-HP panic-roll gate (`z12`⇒60% / `z11`⇒25%).
  New deviation **D36**: `world_flag_n` (`c.n:Z`) modeled as constant false. Field roles: `col 25`
  = the combat-engagement timer; `col 30` = the timed-flee countdown; `col 23` = the home/anchor
  combat tile the leash and give-up arms return to. Boundaries: the anim-driven approach
  sub-branch (`c.a([IZ)`/`c.f`), the leash-arm `m81b` patrol re-eval, the def-flag-0x200 item
  drop, and the still-deferred ranged/projectile attack (proven reachable, no fully-visible slice).
- **`c` sprite-animation ENTITY render transliterated** (increment 20): the depth-sorted
  per-entity render that inc-19 left as D37. Names accepted (all HIGH): `render_entity`
  (`c.a:([IZLGraphics)V`, the flag-dispatched def-cache descriptor → projected sprite blit, the
  bool = the behind/main pass), `render_tile` (`c.a:(IIILGraphics)V`, the elevated tile
  blit; all 8 flip/rotate orientations ported inc-36-B), `zsort_try_insert` (`c.b:(III)Z`, the depth-list insert
  with a prev-hint), `zsort_link` (`c.d:(II)Z`, the sorted insert keyed by `entity_depth_key`),
  `anim_advance` (`c.g:([I)V`, jadx `m99g`, the packed-`col10` frame stepper), `entity_project`
  (`a.a:([I[I)V`, the `[x,y,z]` render projection = `entity_point` + elevation), and
  `entity_depth_key` (`a.c:([I)I`, the z-sort key). The descriptor tables `render_entity` reads are
  the EXISTING `def_*` caches (`def_e`/`def_p`/`def_r`/`def_h`/`def_u`/`def_w`/`def_c`) — no new
  fields. **D37 is RESOLVED for the sprite path**; the split-off **D39** is the composed-character
  MODEL render `render_model` (`c.d:([I,Graphics)V`) for the player (`0x10`) and creatures/NPCs
  (`0x20`), collapsed to a documented no-op (unmodeled M3G/Mascot character). The raised-terrain
  elevation chain (bits 12–14/28–30) is written by the collapsed terrain builder (a boundary), so
  the headline neutralizes it to the terminator; `render_tile`'s own logic is proven hermetically.
- **`c` in-world PAINT transliterated** (increment 19): the state-6 render + the offscreen tile
  cache. The forward-declared render names are now CONFIRMED to HIGH by the port —
  `render_frame` (`c.f:(LGraphics)V`, the clear + `game_state` dispatch), `render_world`
  (`c.d`, the `w[11] != 0` gameplay render), `render_overworld` (`c.q`, the `w[11] == 0`
  render + the player-marker sprite 134), `blit_tile_buffer` (`c.p`, the toroidal cache blit),
  `scroll_tile_cache` (`c.E`, the camera-origin refresh), `render_tiles_to_buffer` (`c.c:(IIII)`,
  the tile-cell blitter), and `alloc_camera_tile_buffer` (`c.K`, **realized** — a mutable
  `gothic-me` Image, retiring the D28 render-path collapse; a duplicate `alloc_tile_buffer`
  symbol was removed). New name accepted: `draw_sprite_frame_world` (`c.b:(IIIIIILGraphics)V`,
  the camera-translating world blit). New fields named: `cache_cols`/`cache_rows` (`c.X`/`c.s`,
  jadx `f134s`), `cache_col_origin`/`cache_row_origin` (`c.H`/`c.af`), `cache_dirty_full`
  (`c.a:Z`, jadx `f135a`). `entity_point` (`a.c:([I[I)V`) made `pub` for `c.q`'s player
  projection. New deviations **D37** (the depth-sorted per-entity render `render_entity`
  `c.a:([IZ)` + the elevated-tile pass `render_tile` `c.a:(III)` collapsed — need the unmodeled
  sprite-animation tables) and **D38** (the flip/rotate tile orientations `b3` 1–7 were
  reference-gated, R10/D23 — **RETIRED inc-36-B**, all 8 now paint via `blit_tile_oriented`).
  The animated-tile page selector `a.f56b` is modeled as its dormant
  init 0. Boundaries: the HUD (`render_world`/`render_overworld` tails) and the loading/pause
  render arms of `render_frame`.
- **Increment 25 — the camera-follow + the in-world HUD.** `update_camera` (`c.k:()V`)
  and `iabs`/`m57a` (`c.a:(I)I`) were pre-named; the port CONFIRMS them to HIGH. New
  fields accepted (HIGH): `camera_target_x` (`c.F:I`, jadx `f168F`) and `camera_target_y`
  (`c.f:I`, jadx `f169f`) — the follow target the camera lerps toward — and `hud_top_margin`
  (`c.u:I`, jadx `f252u`) — the overworld HUD plate height the camera's top clamp reads.
  Each is disambiguated from its same-letter siblings by descriptor `I` (`c.F:[I` is
  `color_palette`; `c.f` also names `font_metrics`/`scroll_region_table`/the attract timer;
  `c.u:[[I` is `def_u` and `c.u:Z` the move-down flag). `iabs` was made `pub(crate)` to
  serve the camera as well as the AI.
- **Increment 25 — the in-world HUD.** Eight `c` render methods named (the health/mana bar
  frame + the interaction sub-plates), each keyed by its `(Graphics)`/`(Graphics,I)` descriptor:
  `paint_health_bar` (`c.m:(Graphics)V`, HIGH — the red HP `fillRect`), `paint_mana_bar`
  (`c.a:(Graphics,I)V`, HIGH — the blue `fillRect`; distinct from the overworld plate
  `c.a:(Graphics)V` and the atlas blits `c.a:(IIII…)V`), `paint_status_bars`
  (`c.b:(Graphics,I)V`, HIGH — the bar FRAME; distinct from `draw_sprite_frame_world`
  `c.b:(IIIIIILGraphics)V`), `paint_gameplay_hud` (`c.c:(Graphics)V`, HIGH; distinct from
  `render_tiles_to_buffer` `c.c:(IIII)V`), and the guarded sub-plates `hud_target_marker`
  (`c.o`), `hud_target_reticle` (`c.e`), `hud_interaction_prompt` (`c.j`), `hud_status_plate`
  (`c.k`) — all `(Graphics)V`, MEDIUM (their dormant guards are exact; their bodies reach the
  interaction-probe / flip-sprite boundaries). `f175b` is confirmed to be the already-named
  `sprite_meta` (the HUD reads it as a layout table); `f176c` is `sprite_regions`. The overworld
  info-plate (`c.a:(Graphics)V`) is left unnamed/no-op pending its font-layout builder (`c.m:()V`).
- **Increment 29 — the trigger-script interpreter + the CONVERSATION screen.** Ten
  new `c` methods accepted to `symbols.toml` (HIGH), keyed by descriptor: the
  conversation lifecycle `start_conversation` (`c.a:(II[I)V`), `conversation_advance`
  (`c.H:()V`), `compute_conversation_region` (`c.r:()V`), `dialogue_text` (`c.a:(I)Ljava/lang/String;`,
  the DIALOGUE-table lookup that falls back to `localized_text`), the two region setters
  `set_scroll_region_view` (`c.a:(IIIII)V`, cols 6..9) / `set_scroll_region_pad`
  (`c.b:(II)V`, col 10); the input `conversation_input` (`c.U:()V`); and the paint
  `paint_conversation` (`c.u`), `paint_conversation_reading` (`c.t`), `paint_conversation_header`
  (`c.a:(Graphics,ILjava/lang/String;)V`). The pre-mapped `run_script_action` (`c.g:([II)V`),
  `run_scripts` (`c.L`), `dispatch_trigger` (`c.a:(IIIIIZ)Z`), and `in_conversation` (`c.q:Z`)
  are CONFIRMED by the port. `validate_symbols --check` = **513** named members. The
  script globals (`c.h/B/N/ak/A:I`), the script gate (`c.o:Z`), the speaker-name id
  (`c.n:I`), and the conversation layout/state fields (`c.b:[String`, `c.B:Z`, `c.i/G/an/aj/au/r/z:I`,
  `c.c:[I`, `c.az:I`, `c.b:J`) stay **behavioral homes** (D-note, low) — their obf letters are
  heavily shared; promote them once a broader field review pins them. **R4 fix:** the
  trigger table `c.t:[[I` had been split into an unpopulated `triggers` mirror + the
  map-load-filled `trigger_table`; consolidated onto the one owner.
- **Increment 30 — the inventory opcodes + the character-screen chrome.** Five new
  `c` methods accepted to `symbols.toml`, keyed by descriptor: the inventory read/take
  over the ONE owner `c.a:[[[I` — `item_count` (`c.a:(II)I`, HIGH), `player_stat`
  (`c.a:(IZ)I`, HIGH, the `player_state` attribute getter), `take_item` (`c.a:(II)V`, HIGH),
  and the deep drop boundary `remove_item_slot` (`c.a:(IIIZZ)I`, MEDIUM — returns an int
  `take_item` ignores; materializes a world entity); plus the screen chrome
  `paint_screen_chrome` (`c.a:(Graphics;ZZZI)V`, HIGH — the inventory/character/settings
  frame + the `w[46]` gold panel, retiring the inc-27 boundary). The pre-mapped inventory
  opcodes 68/69/70/71/72 of `run_script_action` are wired over these. `validate_symbols
  --check` = **518** named members. New behavioral home (D-note, not symbols.toml):
  `screen_tabs_visible` (`HG.d:Z`, **D49** — a DISTINCT boolean field from the `HG.d:I`
  paint cursor `paint_last_drawn_row`; Java `if (HG.d)` forces the boolean identity). The
  collapsed decorative sub-chrome (**D50**): the portrait `c.m`, the scroll-tab header
  `c.a:(Z,I,I,Graphics)V`, and the character-screen item-slot indicator (the slot rect +
  the mana bar `c.a:(Graphics,I)V`). **Boundary (R10 ambiguity):** the `c.Y` inventory
  category-nav arm (`current_menu_id` 19/21/23/24/25) mutates an obfuscation-collided
  category scalar (`HG.a`, shared with the `menus` array + `current_menu_id`) and calls
  the still-boundary `menu_action` (`HG.q`) / `build_menu_strings` id-19 item-row builder —
  needs bytecode field disambiguation; recorded for increment 31.
- **Increment 31 — the inventory item LIST render + nav + USE (over the ONE owner).**
  **The R10 disambiguation:** the obfuscation-collided `HG.a` inventory-category scalar is
  the `I`-descriptor field — `HG.a:I` = `inventory_category` (MEDIUM), DISTINCT from `menus`
  (`HG.a:[[S`) and `current_menu_id` (`HG.a:S`); `c.Y`'s inventory arm and
  `build_inventory_menu` (`HG.b:()V`) `getstatic`/`putstatic` it by the `I` descriptor,
  resolved against the CFR/`javap` bytecode. Also newly named: `selected_item_ref`
  (`HG.c:I`, MEDIUM — the acted row's ref, `field3 & 0x7FFF`); `paint_item_row`
  (`HG.a:(Graphics;String;ZII)I`, MEDIUM — the type-105 icon+name+count row);
  `apply_consumable_effect` (`c.d:([I)V`, HIGH — the consumable stat delta via
  `apply_stat_delta` + `request_sound(33)`); `item_requirement_met` (`c.a:([I)Z`, MEDIUM —
  the col-8 attribute-requirement check); `reconcile_category2_stacks` (`c.t:()V`, MEDIUM —
  the ammo-budget clamp). The pre-mapped `build_inventory_menu` (`HG.b:()V`),
  `entity_display_name` (`a.a:([I)String`), and `use_inventory_item` (`c.d:(II)V`) are now
  PORTED (Rust names aligned to the ledger). `validate_symbols --check` = **524** named
  members. New behavioral home (D-note, not symbols.toml): `screen_header_sprite` (`c.am:I`,
  the chrome header id `126` = character, set by `build_inventory_menu`). **Boundary
  retired:** the `c.Y` menu-19 input arm + the item-row build/paint. **Still boundaries:**
  the EQUIP effect (`c.a:(IIZ)Z`/`c.a:(IIZ)V`, `use_inventory_item` categories 0/1/3/4), the
  EXAMINE/DROP screens (`menu_action` 27/15 → the info detail / overlay), and the menu-21
  container/shop + menu-23/25 settings-page arms.
- **Increment 32 — the dialogue CHOICE list + the message-box dialogue opcode 2.**
  Four new HIGH-confidence `c` methods: `choice_append` (`c.f:(I)V`, opcode 49 —
  resolve + append a choice), `choice_append_string` (`c.a:(Ljava/lang/String;)V` —
  word-wrap into the choice `String[]` and `addElement`), `paint_conversation_choices`
  (`c.s:(Graphics)V` — the bullet+text+`F[13]`-highlight choice list), and
  `set_dialog_context` (`c.c:(III)V` — stash the message-box RESUME `M`/`R`/`ag`).
  **The R4/`javap` disambiguation:** `c.az:I` (`conversation_choice_index`) is a SINGLE
  `int` field — the ONE owner the choice nav (`c.U`) writes, the choice paint (`c.s`)
  highlights, and opcode 51 (`if az==n4 goto n5`, the choice branch) reads; the inc-29
  "distinct static" hedge is retired. Opcode 51 (choice compare) is now ported, SPLIT
  from the still-boundary opcode 55 (LP-training reposition, which also reads `az`).
  New behavioral homes (D-note, not symbols.toml): `dialog_resume_slot` (`c.M:I`,
  DISTINCT by `javap` descriptor from `c.M:[I` the story flags) + `dialog_resume_r`
  (`c.R:I`) + `dialog_resume_ag` (`c.ag:I`). `validate_symbols --check` = **528** named
  members. **Boundaries retired:** the `c.s` choice paint, the `c.U` choice-mode
  scroll/select arms, the opcode-49 choice-append (D48), and the opcode-2 message box.
  **Still boundaries:** opcode 41 (the equip/travel-confirm box → the `menu_action`
  100/102 map-teleport, same subsystem as opcode 45), and opcode 55.
- **Increment 33 — the campaign-trigger opcodes (a script advances the story).**
  Two new HIGH-confidence resolved FIELD identities in `symbols.toml` (the 2-D /
  descriptor shape pins each apart from a heavy obf collision): `c.s:[[I`
  `quest_table` (the `new int[19][4]` quest/journal state — the opcode 80/81 writer,
  DISTINCT from `c.s:[I` `enemies_killed_mask` and the `c.s:I`/`c.s:Z` scalars), and
  `a.e:I` `door_facing` (the `<clinit>`-init-`-1` door-facing override — opcode 46
  writes it, `teleport_player` reads+clears it, DISTINCT from the method `a.e` and the
  `a.e:[[I` def table). `validate_symbols --check` = **530** named members, both
  confirmed real `(obf, descriptor)` pairs in the bytecode. No new METHODS — the
  ported opcodes reuse already-named methods: `configure_map_load` (`b.a:(Lc;IIIZ)V`,
  opcode 45), `dispatch_trigger` (`c.a:(IIIIIZ)Z`, opcode 45's leave-trigger fire —
  now threading the injected clock so its immediate-run path reaches
  `run_script_action`), `apply_stat_delta` (`c.a:(IIZZ[I)V`, opcodes 64/65), and
  `teleport_player` (`c.m71f`, the opcode-46 override's reader). **Boundaries retired:**
  the map-teleport 45, facing 46, entity-clear 48, reward/debit 64/65, and quest-table
  80/81 arms of `run_script_action`; and `dispatch_trigger`'s inc-24 `bl=true` inline-run
  boundary. **Still boundaries:** the entity spawn/despawn/move sim
  (39/40/42/43/44/47/74), give/has-item 66/67, LP-training 54, the quest-marker HUD 75,
  and the travel-confirm box 41 (unblocked by 45's subsystem but not yet ported).
- **Increment 34 — the travel-confirm box (opcode 41 + `menu_action` 100/101).** Two new
  HIGH-confidence resolved FIELD identities in `symbols.toml`, both from the `c.<clinit>`
  declarations (`public static int[] z; public static int g;`) and the case-100/101 usage,
  each disambiguated by descriptor from a heavy obf collision: `c.g:I`
  `travel_resume_slot` (the pending-confirm slot index — DISTINCT from `c.g:J`
  `last_tick_ms`, `c.g:[S` `font_slots`, `c.g:[[I` `def_g`, `c.g:Ljava/lang/String;`
  `boot_about_text`, `c.g:(I)I` `msqrt`, and `c.g:([II)V` `run_script_action`), and
  `c.z:[I` `travel_resume_regs` (the blocked slot's register-array reference — DISTINCT
  from `c.z:()V` `alloc_core_arrays` and `c.z:I` `conversation_region_h`).
  `validate_symbols --check` = **532** named members. **R4:** `z` is a pure ALIAS of
  `active_scripts[g]` (set/cleared in lockstep), so the transliteration folds both into
  ONE `GameCanvas::travel_resume_slot` owner (-1 = no pending; `z` derived); it is
  TRANSIENT UI state, NOT save-wire. No new METHODS — opcode 41 reuses `set_dialog_context`
  (`c.c:(III)V`), `show_message_box` (`c.a:(Ljava/lang/String;Ljava/lang/String;II)V`),
  and `localized_text` (`HG.a:(I)…`); the OK arm reuses `run_script_action`,
  `dispatch_trigger`, and `configure_map_load`. **Boundaries retired:** opcode 41 in
  `run_script_action`, and the `menu_action` 100/101 arms. **Still a boundary:** the
  `menu_action` case 102 sibling-confirm OK arm (a different, unported box arms it —
  opcode 41's box arms 100/101, NOT 102).
- **Increment 34-B — the save-game round trip (`c.e`/`c.d`/`c.o`).** No NEW obf
  identities — the three orchestration methods were already named HIGH in
  `symbols.toml` (`c.e:(I)Z` `save_game`, `c.d:(I)Z` `load_game`, `c.o:(I)Z`
  `save_slot_exists`); this increment ported them (Rust fns match those names) and
  CORRECTED the `c.e`/`c.d` evidence to the wire order resolved from the bytecode
  (`javap -c c`, reading each `getstatic`/`putstatic` descriptor — the CFR/jadx
  single letters collide per descriptor and were re-verified, NOT trusted). The wire:
  an 8-byte `writeLong` timestamp (`c.d:J` slot 3 / `c.a:J` else), then `HG.a:([I)V`
  over `c.w:[I` `player_state`, `c.D:[I` `progress_mask_d`, `c.n:[I`/`c.O:[I`/`c.K:[I`
  `level_bitmask_{n,o,k}`, `c.s:[I` `enemies_killed_mask`,
  `c.t:[I`/`c.M:[I`/`c.J:[I`/`c.p:[I` `level_bitmask_{t,m,j,p}`, then `c.a:[[[I`
  `inventory[6][15]` and `c.s:[[I` `quest_table[19]`; the `w[11]==-1` fix-up reads
  `c.b:[[B` `placement_blobs`. The `s:[[I` wire owner is `quest_table` (the 19-row
  table the opcode 80/81 writer fills), NOT the dead `persistent_state` field the old
  evidence named. `validate_symbols --check` = **532** named members (this increment
  adds no new identities; the total reflects inc-34's two travel fields).
- **Increment 35-A — the EQUIP (wear/wield) item action.** Three new HIGH-confidence
  `c` methods complete `use_inventory_item` (`c.d:(II)V`, promoted MEDIUM→HIGH) for the
  equip categories: `can_equip` (`c.a:(IIZ)Z` — the col-8 attribute-requirement check with
  the R9 message box on failure), `apply_equip_effect` (`c.a:(IIZ)V`, jadx `m69a` — the
  apply/remove wrapper), and `apply_item_stat_effect` (`c.c:([IZ)V` — the flat armour bonus
  `w[27..=29]` + the socketed-rune/inherent effects via the ported `apply_stat_delta`). The
  **two `c.a:(IIZ)` methods are kept apart by RETURN descriptor** (`Z` query vs `V` effect) —
  jadx renames one to `m69a`, CFR preserves both as `a`; `validate_symbols --check` confirms
  both resolve to real `(obf, descriptor)` pairs, so the return-type split is real bytecode,
  not a decompiler artifact. Equip slots `c.w[41..=45]` and stats `c.w[27..=29]` are the ONE
  owner (`player_state`); no struct field added. New behavioral home (D-note, not
  symbols.toml): the effect scratch is the `c` static `int[7]` (jadx `f151h`), modelled
  call-local (D51). `validate_symbols --check` = **535** named members. **Boundary retired:**
  the `use_inventory_item` weapon/off-hand/spell/ammo EQUIP effect. **Still boundaries:**
  EXAMINE (`menu_action` 27 → the menu-24 item-DETAIL screen `HG.f` + `append_info_lines`
  stat-delta comparison; blocked on two `game.rs` fields `f31b`/`f27d` + the list-content
  word-wrap), and the soft EQUIP-key/DROP arms (`menu_action` 13|22|15 → `c.a:(IIIZZ)I`
  drop/materialize + trade).
- **Increment 35-B — the dead `c.s:[[I` mirror removed.** The inc-34-B evidence
  above named the `s:[[I` wire owner `quest_table` and flagged a second, mislabeled
  `s:[[I` ledger entry / `GameCanvas` field, `persistent_state`, as **dead** (only
  its declaration — no reader, no writer, not even allocated: `alloc_core_arrays`
  fills only `quest_table`; the save wire serializes only `quest_table`). This
  increment REMOVES that latent R4/R14 hazard: the `GameCanvas::persistent_state`
  field (`game.rs`) and its `symbols.toml` `c.field s:[[I persistent_state` entry
  are gone, leaving the single live `s:[[I` owner `quest_table` untouched.
  `validate_symbols --check` = **534** named members (was 535 after inc-35-A EQUIP;
  one removed member).
- **Increment 36-A — the EXAMINE item-DETAIL screen (menu 24).** `menu_action` case
  27 (`HG.q:(I)V`) now pushes the screen stack and enters menu 24 (`set_menu_state(24)`),
  retiring the inc-35-A EXAMINE boundary. Four menu-24 methods were **pre-mapped** and are
  now ported (Rust names ALIGNED to the `symbols.toml` semantics, the inc-31 convention):
  `build_item_detail_page` (`HG.f:(I)V` — the per-flag detail builder), `append_info_lines`
  (`HG.a:(String,String,Z)V` — one word-wrapped label/value line via the ported `word_wrap`),
  `build_item_compare_lines` (`HG.a:([I[I)V` — the weapon/armour stat-delta-vs-equipped), and
  `format_signed_delta` (`HG.b:(I)String` — the `" (+N)"`/`" (N)"` suffix); `entity_value`
  (`a.a:([I)I`) was also pre-mapped. Three NEW `symbols.toml` members (MEDIUM): the paint
  `paint_detail_lines` (`HG.a:(Graphics,I)I`) and two fields resolved by **`javap -p HG`**:
  `info_value_cursor` (`HG.b:I`, jadx `f31b`, `<clinit>` -1 — the highlighted value-line
  cursor, a NEW `GameShell` owner) and `screen_tabs_visible` (`HG.d:Z`, jadx `f27d` —
  **promoting the EXISTING inc-30 D49 owner** to `symbols.toml`). The inc-35-A note's
  `f31b`/`f27d` "two new fields" resolves to **one new + one existing** owner (R4, no
  mirrors); `f26d`/`f32b`/`f29a`/`f30b` are the existing `info_title`/`info_subject_item`/
  `info_lines`/`info_values`. The `HG.c:[I` modifier scratch (`f33c`) is modelled call-local
  (R4, no cross-call state). `c.m64a` (the `build_item_compare_lines` requirement gate) is the
  SAME method as `item_requirement_met` (`c.a:([I)Z`, CFR confirms one `boolean a(int[])`).
  `validate_symbols --check` = **537** named members. **Boundary retired:** EXAMINE →
  menu 24. **Still a sub-boundary:** the WEAPON combat-stat cluster inside
  `build_item_compare_lines` (`c.l`/`m102a`/`c(III)`/`m104a`/`v`/`m107c`/`o`/`n`/`k`/
  `a(IIII)`) — the armour half is ported; weapon deferred to inc-37. The `f26d` title
  chrome render rides the inc-30 collapsed header sub-chrome (D50).
- **Increment 37-B — the entity SPAWN/DESPAWN/MOVE script opcodes (39/40/42/43/44/74).**
  Three new `c.b` overloads resolved by **`javap` descriptor** (R10, the `c.b` letter
  collides across many descriptors): `resolve_instance` (`c.b:(II)[I`, jadx `m54b`, HIGH —
  the per-category instance-table switch `0..7 → c.i/n/f115l/f121y/f122f/f116d/q/f118x`,
  distinct from `pick_object_at_tile` `c.a:(II)[I`), `reposition_npc` (`c.b:(III)V`, jadx
  `m100b`, HIGH — unlink/move/relink NPC `i2` + the `0x20` patrol tail), and
  `commit_patrol_path` (`c.b:(I)V`, jadx `m81b`, MEDIUM — the `f123b` patrol-path build, a
  BOUNDARY shared with the `c.m80g` pathfinding success). Six 1-D `[I` **story masks** the
  spawn opcode reads are pinned by descriptor apart from their same-letter 2-D `[[I`
  instance tables + scalar/boolean siblings: `level_bitmask_m/t/o/k/p/j` (`c.M/t/O/K/p/J:[I`,
  MEDIUM), joining the existing `enemies_killed_mask` (`c.s:[I`). The opcode-39 suppression
  **polarity was taken from the `javap -c` bytecode** (`c.g:([II)V` offsets 3000–3153) — the
  jadx decompile's inverted empty-body form is wrong. Reused ported helpers over the ONE
  owner (R4): `link_entity`/`unlink_entity`/`place_entity`/`register_in_occupancy_grid`/
  `entity_descriptor`/`entity_def_type_is_hostile` (`c.j`). `link_entity` (`a.a:([I)V`) and
  `entity_def_type_is_hostile` promoted to `pub(crate)`. `validate_symbols --check` = **546**
  named members. **Boundaries retired:** the `script_opcode_boundary` for 39/40/42/43/44/74.
  **Still boundaries:** opcode 47 (the entity CULL/consume — `a.b():I`/`a.a(I):V`/`c.c(II):V`)
  and the `m81b` patrol-path commit (opcode 43's live-creature reposition tail).
- **Increment 37 — the EXAMINE WEAPON combat-stat cluster (retiring the inc-36-A weapon
  sub-boundary).** `build_item_compare_lines`'s WEAPON (`0x40`) arm now shows the six
  combat-stat lines with the examined weapon temp-equipped and their signed delta vs the
  equipped weapon. Five NEW `symbols.toml` members (MEDIUM), each a `def_e` weapon-stat
  column accessor `c.{v,o,n,k}:([I)I` + the zero-arg equipped-weapon getter, named from
  their EXAMINE display labels (decoded from `EN.MAIN.lng`): `weapon_speed` (`c.v`, col 12,
  "Speed" `m9a(287)`), `weapon_crit_bonus` (`c.o`, col 14, "Critical hits" `m9a(288)`),
  `weapon_damage` (`c.n`, col 11, "Max/Min damage" `m9a(290)/291`), `weapon_range` (`c.k`,
  col 13, "Range" `m9a(69)`), and `equipped_weapon` (`c.a:()[I`, HIGH — `inventory[0][w[42]]`).
  The remaining cluster methods were ALREADY named and are REUSED (widened to `pub(crate)`):
  `weapon_class` (`c.l`), `offense_by_type` (`c.a:(I[I)I`), `damage_min`/`damage_max`
  (`c.a:(III)I`/`c.c:(III)I`), `crit_chance` (`c.a:(IIII)I`), and `hit_chance` (`c.c:(II)I`,
  extracted from `hit_roll`). `validate_symbols --check` = **551** named members (546 after
  inc-37-B spawn, +5 here). **R8 quirk preserved (verified vs `HG.a([I[I)V` bytecode):** the
  equipped block's min/max-damage offence middle arg reuses THIS weapon's class `iL` (local
  slot 4), not the equipped `l2` — the min/max lines use `c.a(iL,w)`, hit/crit use
  `c.a(l2,w)`. **Sub-boundary retired.**
- **Increment 38-A — the inventory DROP arm + `remove_item_slot` materialize.** The soft
  EQUIP-key DROP `menu_action(13)` (`HG.q(13)`) now drops the selected item into the WORLD
  at the player via the deep `remove_item_slot` (`c.a:(IIIZZ)I`) — retiring both the
  `menu_action(13)` boundary and the `remove_item_slot` boundary (its `symbols.toml` entry
  moves MEDIUM→HIGH). Two NEW `symbols.toml` members (HIGH), resolved by descriptor: the
  master-slot allocator `alloc_master_slot` (`c.e:(I)I`, the `a.d` free-slot finder,
  def-flag-partitioned) and `free_instance_row` (`c.a:([[I)I`, the first `col-4 < 0` row of
  a runtime instance table). Under R4 the placement tables ARE the per-category instance
  tables the drop copies into (`c.i`=`Cat0`, `c.n`=`Cat1`, `c.f115l`=`Object`,
  `c.f121y`=`Cat2` — the same `resolve_instance` categories), so the port reuses
  `place_entity`/`link_entity`/`apply_equip_effect` with no duplicate entity table. The
  trailing 3×3 interaction re-probe `c.c:(II)V` was collapsed at this historical point;
  it is now live after the probe landed, and the complete body is per-node certified
  (G-199/G-200/G-201). `validate_symbols --check` = **553** named members
  (551 after inc-37, +2 here). **Still boundaries:** the DROP-key `menu_action(15)` (`c.f:()V`
  active-quickslot use) and the TRADE `menu_action(22)` (blocked on the interaction target
  `c.ai` = the unported probe `c.c:(II)V`, plus the give-transfer `c.a:(Z)V` + the
  value/quantity confirm boxes); the stackable-DROP `0x100` branch of `menu_action(13)` (the
  quantity-spinner box `c.a:(String,String,IIIII)V`).
- **Increment 38-B — the entity CULL/consume script opcode (47) + the interaction
  probe.** Opcode 47 (`run_script_action`, `c.g:([II)V` case 47) consumes a type-5
  "door" instance and re-runs the interaction probe. Three NEW methods resolved by
  **descriptor** (R10): `door_mask_read` (`a.b:()I`, HIGH — `c.n[w[11]]`
  (`level_bitmask_n`) or the area-less `a.d:I` fallback) and `door_mask_write`
  (`a.a:(I)V`, HIGH), the area door-consumed-mask accessors; and `mark_entity_anim_dirty`
  (`c.a:([IZ)V`, HIGH — sets col-10 `0x10000`/`0x20000`), **DISTINCT from
  `advance_model_anim` (`c.a:([IZ)Z`)** — CFR/jadx mis-render the opcode-47 `#440` call as
  the `Z` overload; the bytecode descriptor is `V`. `probe_interaction` (`c.c:(II)V`) and
  `pick_object_at_tile` (`c.a:(II)[I`) were **already named** (the inc-38 recommendation's
  "region recompute" is the interaction probe) — now PORTED: the 3×3 facing-ranked sweep
  picks the top object, stamping the probe key `ai`/`b`/`V` and rebuilding `tooltip_text`
  on a change. Three NEW field owners for the probe key: `pick_object_kind` (`c.b:I`),
  `pick_object_style` (`c.V:I`), `probe_scan_priority` (`c.o:I`, MEDIUM) — pinned by
  descriptor apart from the same-letter `c.b`/`c.o` methods and `c.b:[[I`/`c.o:[[I` tables.
  `world_flag_n` (`c.n:Z`, ex-D36 "constant false") gains its opcode-47 writer.
  **Finding:** `a.d:I` (the `w[11]==-1` door-mask fallback) is the SAME static as the
  existing `departed_level` owner — reused (R4), un-renamed, though `departed_level` reads
  as a misnomer (the level-build reset `a.h()` zeroes it; `a.b()`/`a.a()` treat it as the
  door mask). `validate_symbols --check` = **559** named members (553 after inc-38-A DROP,
  +6 here). **Boundary retired:** the entity-sim opcode 47 (the whole 39/40/42/43/44/47/74
  family is now closed).
- **Increment 38-C — the patrol-path commit (`m81b`).** `commit_patrol_path` (`c.b:(I)V`,
  jadx `m81b`) was already named (a boundary since inc-17); now PORTED. It stamps a
  creature's `f123b` (`creature_aux`) patrol waypoints into the `c.S` occupancy grid
  (`tile_render`): per waypoint, sweep the def-bbox footprint and set the high 16 bits of
  every cell the creature occupies (`(S>>16)&0xFF == i0`) to `0xFFFF`. `reposition_npc`'s
  `0x20` tail now calls it (arg = `(row[2]&0xFFFF0000)>>16`, verified from the `c.b:(III)V`
  bytecode). No new symbols. **Boundary retired:** opcode 43's live-creature reposition
  tail (`reposition_waypoint_boundary` deleted). **Scope correction:** the task expected
  this to also close the `c.m80g` pathfinding success, but that SUCCESS is a larger A* path
  MATERIALIZATION (the `node_parent` back-trace that BUILDS `f123b` + footprint occupancy +
  the `col13 & 64` patrol flag, then `m81b`); porting `m81b` supplies the final stamp and
  fully closes `reposition_npc`, but the surrounding `f123b` BUILD remains a (now narrower,
  message-updated) boundary — see the inc-39 recommendation.
- **Increment 39-A — the TRADE arm + the stackable-DROP quantity spinner.** The
  `menu_action(22)` TRADE flow (sell / give to the probe-resolved target `a.d[c.ai]`) and the
  `menu_action(13)` stackable-DROP count prompt are now PORTED over the ONE inventory owner and
  the ONE container list (`container_contents`, `c.Q`) — both residual `menu_action(13|22)`
  boundaries RETIRED. Five NEW `symbols.toml` members (HIGH), each resolved by **descriptor**
  (R10) against heavily-overloaded obf letters: `give_transfer` (`c.a:(Z)V` — the sell/give
  transfer: materialize, resolve the container base, merge/splice into `Q`, and on a sell pay
  40% of value); `show_quantity_box` (`c.a:(Ljava/lang/String;Ljava/lang/String;IIIII)V` — the
  R9 message-box SPINNER opener, distinct from the `(…II)V` `show_message_box`);
  `resolve_container_slot_base` (`a.a:(I[I)I` — target → `Q` base via `placement_exits`/
  `npc_entities` + the item-category offset, distinct from the `([I)…` `entity_display_name`/
  `entity_value`); `add_gold` (`c.k:(I)Z` — `w[46] += n` clamped ≥ 0); and the field
  `spinner_value` (`c.O:I` — the spinner count, **SAME obf letter as the `c.O:[I` level
  bitmask, split by descriptor**). `remove_item_slot` (`c.a:(IIIZZ)I`) now RETURNS its
  materialized master slot (was discarded) so `give_transfer` can link it. The spinner's
  range/base state (`ar`/`c.K:I`/`c.W:I`) + `@1`/`@x` placeholder scan (`c.T:I`/`c.ay:I`) have
  no ported reader (the `+`/`-` entry + `f207A` render stay boundaries) and are collapsed to
  the one `spinner_value` write. `validate_symbols --check` = **564** named members (559 after
  inc-38-B, +5 here). **Still boundaries:** `menu_action(15)` (`c.f:()V` active-quickslot use)
  and the spinner INPUT side (`message_box_input` `af` `+`/`-` entry + `paint_message_box`
  `f207A` render).
- **Increment 39-B — the interaction MARKER + the EXAMINE title chrome (two render
  readers).** `hud_target_marker` (`c.o:(Graphics)V`) was already named (a guarded
  boundary since inc-25); now PORTED — the sprite-137 pointer over the probed object,
  gating on the probe key `pick_object_kind` (`c.b:I`, jadx `f148b`) `>= 0` and drawing
  frame `pick_object_style` (`c.V:I`) via the world-space blit. The `paint_scroll_tab_header`
  no-op was **mis-typed** `c.a:(Z,I,I,Graphics)V` (a boolean tab strip); jadx resolves the
  `HG.d` collision — the call is `c.a(HG.f26d, 2, 2, graphics)`, i.e. `draw_text_line`
  (`c.a:(String,II,Graphics)V`) drawing the `info_title` STRING (`f26d`). Ported; the
  menu-24 EXAMINE frame now paints the panel title (retires the D50 title boundary).
  **R4 consolidation:** jadx declares `f148b` "renamed from: b" of type `int` — the SAME
  `c.b:I` owner the inc-38-B `pick_object_kind` names, so the older behavioral-home mirrors
  `interact_substate` (`c.f148b:I`) and `sim_scratch_v` (`c.V:I`) were UNSYNCHRONIZED copies
  of `pick_object_kind`/`pick_object_style`; removed, and the `<clinit>` -1 sentinels moved
  onto the one owner (they were on the wrong field, so the marker would have fired at the
  default 0 before any probe). `hud_interaction_prompt` (`c.j`) now reads the same key (its
  D25 tooltip render stays a documented skip). No new symbols (`pick_object_kind`/`_style`
  already named inc-38-B); `validate_symbols --check` = **564** (unchanged by this increment;
  the count is inc-39-A's).
- **Increment 40-B — the `finish_build_level` terrain staging.** `c.a:(IIIIZ)V` is
  named **`rebuild_occupancy_region`** (high): the progress-95 `build_level` pass over a
  `c.S` cell window — clear occupancy bits 14–15, optionally reset the resident
  world-object short to −1, stamp `0x8000` terrain walls by the `tile_walkable` rule
  (`a.b[i7>>1][i6>>1]`: bit `0x8000` clear or low byte `0xFF`), and re-register resident
  entities via `scan_entities(mask 4144)` + `register_in_occupancy_grid` (the `0x1000`
  blocker stamps the cell directly). Bytecode-verified: ONE caller in the five classes
  (`a.c:(II)V` at progress 95, whole grid); the jadx body loses the temp-list walk's
  loop exit — pinned by `javap`. The doc placeholder name `build_render_grid` (a D29
  no-op since inc-12) is superseded. New field name: `a.e:[I` = **`scratch_e`** (high) —
  jadx `f58e`, the `int[4]` cell bbox, THIRD `a.e` beside `door_facing` (`a.e:I`) and
  the `a.e:[[I` def table (JVM fields disambiguate by descriptor, R10). Its `c.a:(ZII)V`
  sibling at progress 50→75 keeps its two ledger names (`schedule_preloads` — the ported
  compact/sort — and `load_flagged_sprites` — the collapsed batch-load loop, lazily
  substituted). `validate_symbols --check` = **566** (+2).
- **Increment 40-A — the spinner INPUT side + `menu_action(15)` quickslot USE.** The
  QUANTITY-SPINNER is now fully interactive and the LAST inventory-action boundary is
  retired. `message_box_input` (`c.af:()V`)'s `f207A` branch is PORTED: the `+`/`-` step
  (`a(116)`/`a(117)`) WRAPS `spinner_value` around `[spinner_min, spinner_max]`, the digit
  keys accumulate `spinner_input_buffer` (`Integer.parseInt` + clamp), and `a(95)` clears;
  `paint_message_box` (`c.l`)'s `f207A` branch substitutes the `@1` price
  (`spinner_base_value × spinner_value`) and `@x` count into a transient body copy
  (`[iadd, imul, iadd, iadd, iadd]`); `show_quantity_box`'s previously-collapsed
  range/base/buffer writes + the `@1`/`@x` line scan (`[iinc]`) now have readers.
  `menu_action(15)` (`HG.q(15)`) is PORTED: `build_quickslot_name` (`c.f:()V`, NEW method,
  HIGH) rebuilds `quickslot_info_text` from the active-quickslot binding
  (`player_state[40]`/`[39]`/`[31+slot]`) — the localized `429` empty line when unbound,
  else the display name (`def_e`/`def_p`/`def_r`/`def_h`/`def_u` name + `def_g` affix
  prefix/suffix for a weapon) — then raises `info_overlay_open` (`c.r`, `f137r`). SEVEN NEW
  field owners (HIGH), each resolved by **descriptor** (R10) against overloaded obf letters:
  `spinner_min` (`c.ar:I`), `spinner_max` (`c.K:I`, split from `level_bitmask_k` `c.K:[I`),
  `spinner_base_value` (`c.W:I`), `spinner_input_buffer` (`c.b:Ljava/lang/String;`),
  `spinner_price_line` (`c.T:I`), `spinner_count_line` (`c.ay:I`), and `quickslot_info_text`
  (`c.a:Ljava/lang/String;`, jadx `f145a`, init null → `Option<String>`; its only reader is
  the boundaried `c.i` info painter — a write-only R7/R14 field like the inc-39-B render
  readers). `validate_symbols --check` = **574** named members (566 after inc-40-B, +8 here).
  **Boundary retired:** the whole inventory-action set (`menu_action` 13/15/22/…) + the
  spinner INPUT side are now closed. **Still a boundary:** the `c.i` info-overlay painter
  (the sole `quickslot_info_text` reader) and the affix/quick-item wheel screens.
- **Increment 41-A — the sound / has-item / quest-marker script opcodes (73/67/75).**
  Three `run_script_action` (`c.g:([II)V`) boundaries retired over their ONE owners. **73**
  `HG.m(n4)` = `request_sound` (already named) plays a sound with no `HG.k()` stop-all.
  **67** the HAS-ITEM query resolves the item instance (`resolve_instance`, `c.b:(II)[I`)
  and pushes room via `inventory_has_room` (**NEW method, `c.b:(I[I)Z`, HIGH**) — a PURE
  has-room read over the one inventory owner `c.a:[[[I` (a free col-4 == -1 slot, or a
  category-2 stack match); the inc-33/37 notes' "add over the instance tables" guess is
  corrected — the bytecode only reads. **75** the QUEST-OBJECTIVE MARKER writes the
  destination area (`Q` = `hud_action_id`, the obf-collided scalar `c.Q:I` — NOT `c.Q:[[I`
  `container_contents` — that the `Q >= 0` action bar and `HG.a(315 + Q)` label render
  also read), the marker icon (`ax`), and the objective teleport spawn (`Y`/`aw`), and
  resets text-region 10's scroll (`c.f(10,-2,0)` = `set_font_slot`) when the destination
  area changes. THREE NEW field owners (HIGH), each resolved by **descriptor** (R10) and
  reset to `-1` in `c.<clinit>`: `quest_marker_icon` (`c.ax:I`), `quest_marker_spawn_x`
  (`c.Y:I`, the scalar field — distinct from the `c.Y` input-handler methods), and
  `quest_marker_spawn_y` (`c.aw:I`). **Still boundaries (deep unported subsystems, not
  forced):** the LP-TRAINING pair **54/55** (the training-menu interaction — `c.a(an,
  471/472, nArray)` open, `c.f(83)`, the `w`/`at`/`av`/`v`/`aq`/`ac`/`m`/`ah`/`an`
  training statics) and the GIVE-ITEM commit **66** (its collect path needs the unported
  marker-direction `c.c:(I[I)V`; the inventory-full path drops the entity into the world
  via the ported `a.a`).
- **`c` scratch/layout fields**: the quick-item wheel layout ints and several
  cursor/scroll ints are unnamed (low value until their screens are ported). The
  conversation/message state machine is now named (increments 28–29).
- **`c.c: [B` `key_up_state` — re-reviewed, the name HOLDS** (flagged inc 4,
  resolved Phase-3 increment 7): with the input machine ported, the FSM is clear —
  `keyReleased` stamps `10` (released), `keyPressed` stamps `0` (pressed/active),
  `reset_key_release_state` (`c.A`) primes all 20 to `10`, and `process_key_edges`
  (`c.P`) retires a held button on `key_up_state ∈ {10, 40}`. It IS the per-button
  release-edge companion to `key_down_state` (the values are FSM sentinels, but the
  field's role is exactly what the name says). `key_up_state` /
  `reset_key_release_state` kept (the `40` sentinel's writer is unported — a
  dialogue/quick-menu path — so it stays a minor open point).
- **`c` state-machine chunk transliterated** (increment 4): `set_state`
  (`c.g:(I)V`), `enter_state` (`c.g:()V`), `reset_key_release_state` (`c.A`),
  `load_master_data` (`c.b:()Z`), and `boot_engine` (`c.i:(I)V`, jadx `m136i`;
  prefix + menu boundary). New field homes named: the three menu/HUD statics
  `hud_overlay_active` (`HG.l:Z`, medium), `menu_flags` (`HG.v:I`, low),
  `menu_selected_index` (`HG.j:I`, medium); `magnitude_lut` (`c.B:[I`, low); and
  the two boot strings `boot_version_text` (`c.e:String`) / `boot_about_text`
  (`c.g:String`), all low confidence.
- **`c` MENU subsystem transliterated** (increment 5): the menu construction
  surface is now named and ported — `set_menu_state` (`HG.g:(I)V`, m27g),
  `clear_menu` (`HG.j:(I)V`, m25j), `build_menu_strings` (`HG.a:(S)V`, m24a),
  `menu_layout` (`HG.a:(S)Z`), `measure_menu_height` (`HG.g:(I)I`),
  `count_menu_rows` (`HG.j:(I)I`; the Rust fn reads `menu_row_count`, renamed in
  the ledger to avoid the `menu_row_count` FIELD clash), `default_menu_index`
  (`HG.d:(I)I`, m22d), `context_byte_for_row` (`HG.a:(I)B`, m20a),
  `find_menu_row_by_arg0` (`HG.a:(II)I`), `insert_menu_row` (`HG.a:(IIIIII)V`),
  `reset_font_offsets` (`HG.j:()V`), `load_promo_url` (`HG.g:()V`), and
  `load_save_times` (`c.ac:()V`). The `c` layout writers `set_scroll_region`
  (`c.a:(IIIII)V`), `set_scroll_region_bounds` (`c.c:(IIIIII)V`),
  `set_scroll_active` (`c.c:(IZ)V`), `set_font_slot` (`c.f:(III)V`), and
  `menu_header_height` (`c.a:(Z)I`, m70a) are ported. New field homes named: the
  menu-construction statics on `GameShell` (`current_menu_id` `a:S`,
  `menu_item_strings` `b:[Ljava/lang/String;`, `menu_list_content`
  `c:[[Ljava/lang/String;`, `menu_row_count` `p:I`, `menu_option_count` `e:I`,
  `menu_context_flags` `a:[B`, `menu_scroll_baseline` `l:I`, `menu_total_height`
  `q:I`, `menu_layout_x/y/w/h` `F/A/n/f:I`) and the layout tables on `GameCanvas`
  (`scroll_region_table` `f:[S`, `font_offset_table` `g:[S`, `screen_width`
  `aC:I`, `screen_height` `l:I`). `load_sprite_frame` (`c.l:(I)Z`) and
  `engine_build` (`c.S:()V`) / `c.s` stay boundaries (the render / engine-build
  increment). `validate_symbols --check` = **341** named members.
- **`c`/`HG` RENDER path transliterated** (increment 6): the sprite atlas and menu
  paint are now named and ported — `init_sprite_atlas` (`c.S:()V`),
  `read_packed_sprite` (`c.b:(II)Z`), `load_sprite_frame` (`c.c:(II)Z`),
  `load_sprite_frame_default` (`c.l:(I)Z`), `mark_sprite_request` (`c.g:(II)V`),
  `schedule_preloads` (`c.a:(ZII)V`), and the sprite blit `draw_sprite_frame`
  (`c.a:(IIIILGraphics;)V`) with its `_transformed` (`(IIIIIILGraphics;)V`) and
  `_impl` (`(IIIIIIIILGraphics;)V`) overloads; on `HG`, `paint_menu`
  (`a:(LGraphics;)V`, m26a), `paint_menu_background` (`b:(LGraphics;)V`),
  `paint_menu_item` (`a:(LGraphics;LString;IZ)I`), `paint_menu_footer`
  (`a:(LGraphics;)I`), `scroll_to_selected` (`a:(III)V`), and `load_palette`
  (`a:()[I`, m1a). New field homes named: `image_read_len` (`c.E:I`) and
  `last_loaded_sprite` (`c.U:I`); `sprite_frames`/`sprite_regions`/
  `sprite_index_stream`/`fonts` retyped to concrete `Image`/`ByteSource`/`Font`.
  The six `paint_menu` scroll-state statics (`HG.i/n/g:Z`, `HG.o/d/D:I`) are
  behavioral homes (D24, not the ledger). Reference-gated: the flip/rotate/scale
  sprite transforms (D23) stay boundaries.
  `validate_symbols --check` = **355** named members.
- **`c` TEXT draw transliterated** (increment 26): the menu-label text renders.
  The three `c.a` text overloads are ported — `draw_text_line`
  (`a:(LString;IILGraphics;)V`, the region+font entry), `draw_text_lines`
  (`a:([LString;IILGraphics;)V`, the per-line layout), and `draw_string_clipped`
  (`a:(LString;IIIILGraphics;)V`, the clipped `drawString` primitive) — so the
  main-menu label rows paint real glyphs (retiring D25). Text is drawn with MIDP
  `Graphics.drawString` over the system fonts, NOT a `.lng` glyph atlas (the `.lng`
  files are plain string tables); the device-ROM glyph bitmaps are unrecoverable,
  so `gothic-me` supplies a substitute 5×7 bitmap face (`font_glyphs.rs`) whose
  char→glyph map refuses non-ASCII (R11). At increment 26 the word-wrap and
  `z6` vertical-marquee cursor were still boundaries; increment 27 and the later
  strict `draw_text_lines` audit retired both.
- **`HG`/`c` TEXT infra completed** (increment 27): the two `HG` text-layout
  helpers are named and ported — `word_wrap`
  (`HG.a:(LString;LFont;II)[LString;`, the greedy multi-line line-breaker; retires
  the `draw_text_line` `& 32` boundary — the list/settings/dialogue unblock) and
  `build_font_metrics` (`HG.d:()V`, the `font_metrics` builder that measures
  `[x_off, y_off, line_height]` per font by rendering `"(Fg)"`). The overworld
  info-plate PAINT `c.a:(LGraphics;)V` (the top level-name banner) is ported into
  `render_overworld` (was the `hud_render` no-op): the bevel/fill rects + the
  level-name text via `draw_text_line(region 11, font 2)` render, the identity
  corner sprites paint, the mirrored corners are D38 flips. `class_init` gained the
  `c.<clinit>` sentinel `hud_action_id = -1` (`c.Q`, the info-plate action-bar
  guard). Boundaries recorded: the plate LAYOUT builder `c.m:()V` (a
  `finish_build_level` builder), the `Q >= 0` action bar, and the interaction
  tooltip `c.j` (needs the unmodeled interaction-probe state).
  `validate_symbols --check` = **495** named members.
- **The PAUSE + MESSAGE-BOX screens** (increment 28): the overlay screens the
  text layer unblocked. Named + ported: the message box PAINT `paint_message_box`
  (`c.l:(LGraphics;)V`) + its shared bevelled frame `paint_dialog_frame`
  (`c.g:(LGraphics;)V`); the box OPENERS `show_message_box`
  (`c.a:(LString;LString;II)V`, word-wrap body + panel geometry + regions 7/8) and
  `show_message_box_localized` (`c.b:(IIII)V`); the box INPUT `message_box_input`
  (`c.af:()V`, the soft-key dismiss → `menu_action`); the PAUSE overlay
  `paint_pause_overlay` (`c.n:(LGraphics;)V`, the F[3] fill + about block); the
  pause lifecycle `enter_pause` (`c.I:()V`, already pre-mapped) + `resume`
  (`c.a:()V` = jadx `m135a`); and the paused cheat matcher `check_cheat_code`
  (`c.d:()Z`, collapsed to no-match — its god-mode/stat/HP effects + Nokia vibra are
  a boundary). `process_input_actions` (`c.Y`) took a `&dyn Clock` (D40) for the
  pause sound pause/resume. New `GameCanvas` behavioral homes (D-note, not yet
  symbols.toml): `message_box_body`/`_header`/`_height`/`_top` (`c.c:[String`/
  `c.h:String`/`c.a:I`/`c.j:I`), `soft_key_left/right_action` (`c.L:I`/`c.aB:I`,
  init -1), `cheat_code_accum` (`c.e:J`). `validate_symbols --check` = **503**
  named members.
- **`c`/`HG` INPUT + menu nav transliterated** (increment 7): the key-edge machine
  and menu navigation are named and ported — on `c`, `key_pressed`/`key_released`/
  `key_repeated`, `process_key_edges` (`c.P`), `action_row_index` (`c.b:(I)I`),
  `is_action` (`c.a:(I)Z`), `clear_action_state` (`c.C`), and
  `process_input_actions` (`c.Y`, menu arm + boundaries); on `HG`, `navigate_down`
  (`e:()V`), `navigate_up` (`o:()V`), `select_menu_row` (`i:()V`), `menu_back`
  (`n:()V`), `count_selectable_rows` (`i:(I)I`, m21i), `last_selectable_row`
  (`c:(I)I`, m23c), and the boundary `menu_action` (`q:(I)V`). The four D24 paint
  scroll cursors the nav consumes (`paint_can_scroll_down` `HG.i:Z`,
  `paint_can_scroll_up` `HG.n:Z`, `paint_first_hidden_row` `HG.o:I`,
  `paint_scroll_marker_row` `HG.D:I`) are PROMOTED to the ledger (medium). New
  behavioral homes (NOT the ledger, D26): `slide_timer_ms` (`c.f:J`) and the five
  `process_input_actions` modal-lock booleans (`c.j/r/h/A/p:Z`).
  `validate_symbols --check` = **366** named members.
- **`c` composed-character MODEL render named + transliterated** (increment 21): the
  paper-doll render is named end to end — `render_model` (`c.d:([I,Graphics)V`),
  `load_model` (`c.c:(I)V`/m97c), `set_model` (`c.d:([II)V`), `set_anim`
  (`c.f:([II)V`/m95f, pre-existing), and the packed model-state accessors
  `model_slot_index` (`c.q`), `model_stream_index` (`c.u`), `model_frame_index`
  (`c.e`), `model_state_index` (`c.s`) — the `col7`/`col8` model fields — beside the
  pre-existing `anim_frame` (`c.p`, the part index). The `.mdl` body sections map onto
  one `Model` owner (R4). `validate_symbols --check` = **467** named members.
- **`c` model WALK-CYCLE stepper + the `c.e` spawn-init model tail** (increment 22): the
  per-tick animation stepper `advance_model_anim` (`c.a:([IZ)Z`) + the time getter
  `model_anim_time` (`c.g:([I)I`) advance the stream index `iU` `render_model` reads, wired
  at `update_npcs`' trailing advance. The `c.e`/m75e model tail is named + ported —
  `model_channel_set` (`c.c:([III)V`), `set_model_frame` (`c.e:([II)V`), `set_model_state`
  (`c.i:([II)V`), the group channel writers `set_model_channel_a/b/c` (`c.b/d/a:([III)V`), and
  the `model_anim_state_map` `<clinit>` field (`c.f187a`, `[[B`), so a live `b.run` sets real
  creatures up as model entities. `weapon_anim_select` (m76b, `c.b:(I[I)V`) is named as a
  boundary (unmodeled weapon instances). `set_anim` (`c.f`/m95f) and `c.p` are now singly-owned
  in `model.rs` (the `world.rs` placeholder duplicate retired, R4).
  `validate_symbols --check` = **477** named members.
- **`c` player firing/combat + walk-anim** (increment 23): the player-sim tail of `c.Z`
  (`player_move_tick`) animates the player's own model and lands a melee swing. The crit
  math is named — `crit_roll` (`c.a:(IIII)Z`) and `crit_chance` (`c.a:(IIII)I`), the player
  swing's damage-doubling roll — completing the player-attacker branch of
  `attack_damage_value` (the inc-17 boundary). `compute_and_apply_damage` (`c.a:([I[I[I)I`)
  now takes the attacker row + target ref directly, so the creature swing (`c.a(q[n],a.d[s],…)`)
  and the player swing (`c.a(w,q[C],…)`) share one owner (R4); `direction_from_delta`
  (`facing`, `c.b:(II)I`) is reused for the player's swing facing. `validate_symbols --check`
  = **479** named members.
- **Increment 24 (the game loop runs live).** The run-loop tick + New-Game path lands.
  Two genuinely new names: `apply_stat_delta` (`c.a:(IIZZ[I)V`, the stat-apply switch the
  HP regen drives) and `overworld_random_encounter` (`c.e:()Z`, the post-move wilderness
  roll, guarded off on level maps). The rest of the increment's `c` methods reuse the
  Phase-2 pre-mapped semantics — `run_scripts` (`c.L`), `update_projectiles`/`update_particles`/
  `update_spells` (`c.x`/`c.i`/`c.p`, the `world_step` FX drivers), `update_camera` (`c.k`,
  collapsed this increment), `dispatch_trigger` (`c.a:(IIIIIZ)Z`), `run_script_action`
  (`c.g:([II)V`), `teleport_player` (`c.f:(II)V` = jadx m71f, the spawn/teleport placement),
  `alloc_core_arrays` (`c.z`) and `init_new_game_player` (`c.l`, the New-Game character reset).
  `GameShell` gained `game_in_progress` (`HG.e:Z`, the in-progress flag the New-Game arm sets;
  medium — distinct from the `HG.e:[B` context register and `HG.e:I` `menu_option_count`).
  `main_loop_tick` (`c.run`) took the host frame-drive signature `(g, gfx, clock)` (D40).
  `validate_symbols --check` = **482** named members.
- **Save slots 2 vs 3** are inferred manual/auto — unconfirmed.
- **Audio booleans** `sound_priority_ties_win`, `rewind_before/after_start`,
  `audio_defer_mode` are behaviorally inferred (medium) — pin against an emulator
  capture.
- **Cross-fork transfer**: names hold **verbatim** for `pl_en_v10` (byte-
  identical code). For the `ru`/`de` forks the shapes overlap 0.72–1.0 (Phase 1)
  but bodies are recompiled; a shape-diff pass should confirm each member’s
  identity before reusing a name there.

## Gates (this phase)

| Gate | Command | Can-fail proof |
| --- | --- | --- |
| Numeric-shape authority (R8) | `python3 tools/java/validate_numeric_shape.py --check` | `python3 tools/java/validate_numeric_shape.py --self-test` |
| Symbols ledger integrity (R10/R14) | `python3 tools/java/validate_symbols.py --check` | `python3 tools/java/validate_symbols.py --self-test` |
| Exhaustive raw-field identity bijection | `python3 tools/java/validate_field_identities.py --check` | `python3 tools/java/validate_field_identities.py --self-test` |

All are wired into `just check` with their negative controls. The field-identity
gate is the inverse guarantee the original naming phase lacked: 428 canonical
owners are unique, and four explicit call-local erasures complete the 432-field
baseline inventory.
