package defpackage;

import java.io.DataInputStream;
import java.io.IOException;

/**
 * The world/level model — obfuscated class {@code a} of the
 * {@code handygames_en_v10} baseline.
 *
 * <p>The original class loads the {@code d} data pack, owns the master entity
 * table and tile map, and computes derived stats. This canonical source is
 * recovered incrementally from the baseline bytecode (the authority) with the
 * jadx/CFR decompiles as drafting aids; member names come from
 * {@code java/reconstruction/symbols.toml} (behavioral names are marked).
 *
 * <p>Recovered so far: the surface the trigger byte-script interpreter
 * ({@link GameCanvas#run_script_action}) dispatches into. Bodies marked
 * {@code NOT YET RECOVERED} exist in the original; only their recovery is
 * pending.
 */
public final class World {

    /**
     * {@code a.<init>:()V} — the implicit default constructor (a bare
     * {@code super()}). {@code World}'s state is all static, held on the Rust
     * {@code Game} struct, so the instance constructor has no Rust equivalent (erased).
     */
    public World() {
    }

    /** {@code a.e:I} — the door-facing override the next map's spawn consumes. */
    public static int door_facing = -1;

    /**
     * {@code a.d:I} — {@code departed_level}: the area-less ({@code
     * player_state[11] == -1}) fallback slot for the door-consumed bitmask
     * ({@code door_mask_read}/{@code door_mask_write}); the level-build reset
     * zeroes it (the historical "departed level" name is a likely misnomer).
     */
    public static int departed_level;

    /**
     * {@code a.s:I} — {@code gen_terrain_kind}: the generated map's terrain KIND
     * ({@code try_load_map} stamps the folded value; 2 selects the 435
     * return-label text). Nee {@code loading_map}, a boundary-era misread.
     */
    public static int gen_terrain_kind;

    /** {@code a.a:Z} — whether the level build must (re)allocate the render grid. */
    public static boolean rebuild_tiles = true;

    /** {@code a.F:I} — the tile grid height. */
    public static int tile_grid_height = -1;

    /** {@code a.r:I} — the tile grid width. */
    public static int tile_grid_width = -1;

    /** {@code a.N:I} — the packed level-origin id; its high short picks the music zone. */
    public static int level_origin_id = 0;

    /** {@code a.a:I} — {@code party_kind_count}: the wilderness-party kind count (1-2). */
    public static int party_kind_count;

    /** {@code a.j:[I} — {@code party_kinds}: the shuffled eligible creature def types. */
    public static int[] party_kinds;

    /** {@code a.i:[I} — {@code party_group_sizes}: the per-kind group size (3..6). */
    public static int[] party_group_sizes;

    /** {@code a.m:[I} — {@code party_candidate_counts}: the per-kind candidate count (max 2). */
    public static int[] party_candidate_counts;

    /** {@code a.g:[[I} — {@code party_candidates}: the per-kind shuffled candidate def indices. */
    public static int[][] party_candidates;

    /**
     * {@code a.m:()V} — {@code roll_wilderness_party}: build the overworld-encounter
     * party tables from the creature defs — the level-eligible type list (dedup,
     * shuffle), the 1-2 kind count, and per kind the shuffled candidate defs, the
     * capped candidate count, and the level-scaled 3..6 group size.
     */
    public static void roll_wilderness_party() {
        System.gc();
        party_kinds = new int[GameCanvas.npc_defs.length];
        party_group_sizes = new int[GameCanvas.npc_defs.length];
        party_candidate_counts = new int[GameCanvas.npc_defs.length];
        party_candidates = new int[2][GameCanvas.npc_defs.length];
        int kinds = 0;
        for (int i = 0; i < GameCanvas.npc_defs.length; ++i) {
            if (GameCanvas.npc_defs[i][5] - 3 <= GameCanvas.player_state[18]
                    && GameCanvas.npc_defs[i][27] < 5) {
                int seen = 0;
                while (seen < kinds && party_kinds[seen] != GameCanvas.npc_defs[i][27]) {
                    ++seen;
                }
                if (seen == kinds) {
                    party_kinds[kinds++] = GameCanvas.npc_defs[i][27];
                }
            }
        }
        if (kinds == 0) {
            party_kinds[kinds++] = GameCanvas.npc_defs[0][27];
        }
        for (int i = 0; i < kinds; ++i) {
            int from = GameShell.random_below(kinds);
            int to = GameShell.random_below(kinds);
            int kind = party_kinds[from];
            party_kinds[from] = party_kinds[to];
            party_kinds[to] = kind;
        }
        party_kind_count = 1;
        if (kinds > 1 && GameShell.random_below(5) == 0) {
            ++party_kind_count;
        }
        if (party_kind_count > 2) {
            party_kind_count = 2;
        }
        for (int k = 0; k < party_kind_count; ++k) {
            int kind = party_kinds[k];
            int count = 0;
            for (int i = 0; i < GameCanvas.npc_defs.length; ++i) {
                if (GameCanvas.npc_defs[i][27] == kind
                        && GameCanvas.npc_defs[i][5] - 3 <= GameCanvas.player_state[18]) {
                    party_candidates[k][count++] = i;
                }
            }
            if (count == 0) {
                party_candidates[k][count++] = 0;
            }
            for (int i = 0; i < count; ++i) {
                int from = GameShell.random_below(count);
                int to = GameShell.random_below(count);
                int candidate = party_candidates[k][from];
                party_candidates[k][from] = party_candidates[k][to];
                party_candidates[k][to] = candidate;
            }
            if (count > 2) {
                count = 2;
            }
            party_candidate_counts[k] = count;
            int levels = 0;
            for (int i = 0; i < count; ++i) {
                levels += GameCanvas.npc_defs[party_candidates[k][i]][5];
            }
            int size = GameCanvas.player_state[18] * 5 / (levels / count + 1) + 1;
            if (size < 3) {
                size = 3;
            }
            if (size > 6) {
                size = 6;
            }
            party_group_sizes[k] = size;
        }
    }

    /** {@code a.b:[[I} — the level tile map. */
    public static int[][] tile_map = null;

    /** {@code a.i:I} — the tile cell width (pixels). */
    public static int tile_cell_width = 16;

    /** {@code a.p:I} — the tile cell height (pixels). */
    public static int tile_cell_height = 16;

    /** {@code a.b:I} — {@code map_category}: the map-category selector the placement parsers consume. */
    public static int map_category;

    /** {@code a.j:I} — {@code placement_item_count}: the live item-row count {@code read_placement_items} stamps. */
    public static int placement_item_count;

    /** {@code a.B:I} — {@code tally_b}: a placement tally {@code read_map_section} zeroes. */
    public static int tally_b;

    /** {@code a.J:I} — {@code tally_j}: the placement-item tally ({@code read_placement_items} sizing). */
    public static int tally_j;

    /** {@code a.l:I} — {@code tally_l}: a placement tally {@code read_map_section} zeroes. */
    public static int tally_l;

    /** {@code a.K:I} — {@code tally_k}: a placement tally {@code read_map_section} zeroes. */
    public static int tally_k;

    /** {@code a.n:I} — {@code tally_n}: a placement tally {@code read_map_section} zeroes. */
    public static int tally_n;

    /** {@code a.E:I} — {@code tally_e}: a placement tally {@code read_map_section} zeroes. */
    public static int tally_e;

    /** {@code a.c:I} — {@code tally_c}: a placement tally {@code read_map_section} zeroes. */
    public static int tally_c;

    /**
     * {@code a.c:(II)V} — {@code build_level}: the level-build driver. Steps the
     * loading-bar percent and runs the {@code c.*}/{@code a.*} builders in the
     * exact retail order: the render-grid allocation (every third cell's low
     * short preset to -1), the terrain/collision table builders, the entity
     * grid + master entity table, the player spawn, NPC init, the render/sim
     * table inits, the whole-grid occupancy staging, and finally the region
     * music track derived from the level origin's high short.
     */
    public static void build_level(int spawn_x, int spawn_y) {
        LevelLoadTask.PROGRESS_PERCENT = 25;
        if (rebuild_tiles) {
            GameCanvas.tile_render = new int[tile_grid_height * 2 * (tile_grid_width * 2) * 3];
            for (int i = 0; i < GameCanvas.tile_render.length; i += 3) {
                GameCanvas.tile_render[i] = GameCanvas.tile_render[i] & 0xFFFF0000;
                GameCanvas.tile_render[i] = GameCanvas.tile_render[i] | 0xFFFF;
            }
        }
        GameCanvas.build_vertical_runs();
        GameCanvas.alloc_camera_tile_buffer();
        GameCanvas.build_table_j();
        GameCanvas.build_table_o();
        GameCanvas.build_table_v();
        alloc_entity_spatial_grid();
        build_entity_table();
        LevelLoadTask.PROGRESS_PERCENT = 50;
        LevelLoadTask.PROGRESS_PERCENT = 50;
        GameCanvas.teleport_player(spawn_x, spawn_y);
        GameCanvas.init_entities_after_load();
        build_region_track();
        GameCanvas.load_flagged_sprites(true, 50, 75);
        LevelLoadTask.PROGRESS_PERCENT = 75;
        LevelLoadTask.PROGRESS_PERCENT = 75;
        LevelLoadTask.PROGRESS_PERCENT = 77;
        GameCanvas.build_particles();
        LevelLoadTask.PROGRESS_PERCENT = 79;
        GameCanvas.init_quickslot_layout();
        LevelLoadTask.PROGRESS_PERCENT = 81;
        GameCanvas.build_spells();
        LevelLoadTask.PROGRESS_PERCENT = 84;
        GameCanvas.init_target_plate_layout();
        LevelLoadTask.PROGRESS_PERCENT = 86;
        GameCanvas.compute_conversation_region();
        LevelLoadTask.PROGRESS_PERCENT = 88;
        GameCanvas.snap_camera_to_player();
        LevelLoadTask.PROGRESS_PERCENT = 90;
        build_door_stock();
        LevelLoadTask.PROGRESS_PERCENT = 93;
        build_container_stock();
        LevelLoadTask.PROGRESS_PERCENT = 95;
        GameCanvas.rebuild_occupancy_region(0, 0, tile_map[0].length * 2, tile_map.length * 2, true);
        LevelLoadTask.PROGRESS_PERCENT = 97;
        LevelLoadTask.PROGRESS_PERCENT = 100;
        short zone = (short) ((level_origin_id & 0xFFFF0000) >> 16);
        int zone_copy = zone; // the original's dead re-store of the switch operand
        switch (zone) {
            case 3:
            case 5: {
                GameCanvas.region_music_track = 4;
                break;
            }
            case 4:
            case 6: {
                GameCanvas.region_music_track = 5;
                break;
            }
            case 7: {
                GameCanvas.region_music_track = 6;
                break;
            }
            default: {
                GameCanvas.region_music_track = 3;
            }
        }
        GameCanvas.hud_action_id = -1;
        GameCanvas.paused = false;
        System.gc();
    }

    /** {@code a.d:[[I} — the master entity table ({@code entities[i]} is entity i). */
    public static int[][] entities = null;

    /**
     * {@code a.a:([I)Ljava/lang/String;} — {@code entity_display_name}: the def
     * row's localized name, wrapped (when the {@code 0x20000} modifier flag is
     * set) with the {@code def_g} prefix (col 7) and/or suffix (col 6) words,
     * separated by single spaces; null for an undescribed row.
     */
    public static String entity_display_name(int[] entity) {
        int[] def = GameCanvas.entity_descriptor(entity);
        if (def == null) {
            return null;
        }
        String name = GameShell.localized_text(def[0]);
        if ((entity[3] & 0x20000) != 0) {
            if (entity[7] >= 0) {
                name = GameShell.localized_text(GameCanvas.def_g[(short) ((entity[7] & 0xFFFF0000) >> 16)][0])
                        + " " + name;
            }
            if (entity[6] >= 0) {
                name = name + " "
                        + GameShell.localized_text(GameCanvas.def_g[(short) ((entity[6] & 0xFFFF0000) >> 16)][0]);
            }
        }
        return name;
    }

    /**
     * {@code a.a:([I)I} — {@code entity_value}: the def row's base value (col 4)
     * plus, for a MODIFIED record ({@code 0x20000}), a markup of 150% of the base
     * scaled by the summed positive affix magnitudes (cols 6/7 low shorts) >> 2.
     */
    public static int entity_value(int[] entity) {
        int value = GameCanvas.entity_descriptor(entity)[4];
        if ((entity[3] & 0x20000) != 0) {
            int mags = 0;
            if (entity[6] > 0) {
                mags = 0 + (short) (entity[6] & 0xFFFF);
            }
            if (entity[7] > 0) {
                mags += (short) (entity[7] & 0xFFFF);
            }
            value += value * 150 / 100 * (mags >> 2);
        }
        return value;
    }

    /**
     * {@code a.a:(I[I)I} — {@code resolve_container_slot_base}: the container
     * entity's base index into {@code GameCanvas.container_contents}. NOT YET RECOVERED.
     */
    public static int resolve_container_slot_base(int entity_index, int[] item) {
        short source = (short) ((entities[entity_index][2] & 0xFFFF0000) >> 16);
        if ((entities[entity_index][3] & 0x1000) != 0) {
            return (short) (GameCanvas.placement_exits[source][9] & 0xFFFF);
        }
        if ((entities[entity_index][3] & 0x20) != 0) {
            int base = GameCanvas.npc_entities[source][17] & 0xFFFF;
            if (item != null) {
                if ((item[3] & 0x80) != 0) {
                    base++;
                } else if ((item[3] & 0x100) != 0) {
                    base += 2;
                } else if ((item[3] & 0x2000) != 0) {
                    base += 3;
                }
            }
            return base;
        }
        return -1;
    }

    /** {@code a.a:([I[I)Z} — {@code bbox_intersect}: do the boxes overlap (inclusive)? */
    public static boolean bbox_intersect(int[] a, int[] b) {
        return a[0] <= b[2] && a[1] <= b[3] && a[2] >= b[0] && a[3] >= b[1];
    }

    /**
     * {@code a.a:([I[II)Z} — {@code reachable_within}: does the attacker's box,
     * grown by {@code range} on every side, overlap the target's?
     */
    public static boolean reachable_within(int[] attacker, int[] target, int range) {
        entity_bbox(attacker, scratch_r);
        entity_bbox(target, scratch_l);
        scratch_r[0] = scratch_r[0] - range;
        scratch_r[1] = scratch_r[1] - range;
        scratch_r[2] = scratch_r[2] + range;
        scratch_r[3] = scratch_r[3] + range;
        return bbox_intersect(scratch_r, scratch_l);
    }

    /**
     * {@code a.c:([I[I)V} — {@code entity_point}: the entity's reference point
     * into {@code out[0..1]} — the door-pair midpoint (0x800), the exact
     * position (0x8), or the tile origin plus the packed col-5 sub-tile offset
     * (0x1000) / the 2048 tile centre.
     */
    public static void entity_point(int[] entity, int[] out) {
        if ((entity[3] & 0x800) != 0) {
            out[0] = entity[4] + entity[6] >> 1;
            out[1] = entity[5] + entity[7] >> 1;
            return;
        }
        if ((entity[3] & 8) != 0) {
            out[0] = entity[4];
            out[1] = entity[5];
            return;
        }
        int x = (short) (entity[0] & 0xFFFF) << 12;
        int y = (short) ((entity[0] & 0xFFFF0000) >> 16) << 12;
        if ((entity[3] & 0x1000) != 0) {
            x += (short) (entity[5] & 0xFFFF);
            y += (short) ((entity[5] & 0xFFFF0000) >> 16);
        } else {
            x += 2048;
            y += 2048;
        }
        out[0] = x;
        out[1] = y;
    }

    /**
     * {@code a.q:()V} — {@code unload_world}: the full world/canvas teardown run
     * when leaving a game (menu "exit to menu" / save-and-exit) and between
     * {@code map_exists} preload passes: the eleven teardown callees, then every
     * per-map table nulled and the sim flags reset.
     */
    public static void unload_world() {
        GameCanvas.clear_location_banner();
        GameCanvas.clear_quickslot_name();
        GameCanvas.free_table_j();
        GameCanvas.free_effect_tables();
        free_entity_spatial_grid();
        free_entity_table();
        GameCanvas.unload_transient_sprites();
        GameCanvas.free_model_pages();
        GameCanvas.clear_target_plate();
        GameCanvas.free_tile_buffer();
        GameCanvas.clear_text_cache();
        tile_grid_width = -1;
        tile_grid_height = -1;
        tile_map = null;
        GameCanvas.tile_render = null;
        GameCanvas.creature_aux = null;
        GameCanvas.npc_entities = null;
        GameCanvas.placement_category_0 = null;
        GameCanvas.placement_category_1 = null;
        GameCanvas.placement_objects = null;
        GameCanvas.placement_items = null;
        GameCanvas.placement_exits = null;
        GameCanvas.placement_category_2 = null;
        GameCanvas.placement_markers = null;
        GameCanvas.container_contents = null;
        tally_c = 0;
        tally_e = 0;
        GameCanvas.placement_blobs = null;
        GameCanvas.triggers = null;
        GameCanvas.player_state[11] = -1;
        GameCanvas.region_music_track = 3;
        GameCanvas.in_conversation = false;
        GameCanvas.in_message_box = false;
        for (int i = 0; i < GameCanvas.active_scripts.length; ++i) {
            GameCanvas.active_scripts[i][0] = 0;
        }
        placement_item_count = 0;
        GameCanvas.sim_frozen = false;
        GameCanvas.scripted_input_lock = false;
        System.gc();
    }

    /**
     * {@code a.d:([I[I)V} — {@code entity_bbox}: the entity's world-space box
     * {@code [x0, y0, x1, y1]} into {@code out}: the reference point plus the
     * flag-selected half-extents (0x10 the fixed player box; 0x20 the npc def's
     * packed cols 2/3; 0x1000 the def_w cols 2/3 — the later flags overwrite).
     */
    public static void entity_bbox(int[] entity, int[] out) {
        entity_point(entity, scratch_q);
        short x0 = 0;
        short x1 = 0;
        short y0 = 0;
        short y1 = 0;
        if ((entity[3] & 0x10) != 0) {
            x0 = -1024;
            x1 = 1024;
            y0 = -2048;
            y1 = 256;
        }
        if ((entity[3] & 0x20) != 0) {
            int[] def = GameCanvas.npc_defs[entity[11]];
            x0 = (short) (def[2] & 0xFFFF);
            y0 = (short) ((def[2] & 0xFFFF0000) >> 16);
            x1 = (short) (def[3] & 0xFFFF);
            y1 = (short) ((def[3] & 0xFFFF0000) >> 16);
        }
        if ((entity[3] & 0x1000) != 0) {
            int[] def = GameCanvas.def_w[entity[4]];
            x0 = (short) (def[2] & 0xFFFF);
            y0 = (short) ((def[2] & 0xFFFF0000) >> 16);
            x1 = (short) (def[3] & 0xFFFF);
            y1 = (short) ((def[3] & 0xFFFF0000) >> 16);
        }
        out[0] = scratch_q[0] + x0;
        out[1] = scratch_q[1] + y0;
        out[2] = scratch_q[0] + x1;
        out[3] = scratch_q[1] + y1;
    }

    /** {@code a.b:([I[I)V} — {@code bbox_center}: the box centre {@code [cx, cy]} into {@code out}. */
    public static void bbox_center(int[] entity, int[] out) {
        entity_bbox(entity, scratch_k);
        out[0] = scratch_k[2] + scratch_k[0] >> 1;
        out[1] = scratch_k[3] + scratch_k[1] >> 1;
    }

    /**
     * {@code a.a:([II)I} — {@code scan_entities}: the first entity whose box
     * overlaps {@code box} under the flag mask, or -1 (the walk continues via
     * the col-1 high-short link). NOT YET RECOVERED.
     */
    public static int scan_entities(int[] box, int mask) {
        if (mask == 0) {
            return -1;
        }
        int head = -1;
        int x0 = (box[0] >> 12) - 6;
        int y0 = (box[1] >> 12) - 6;
        int x1 = (box[2] >> 12) + 6;
        int y1 = (box[3] >> 12) + 6;
        if (x0 < 0) {
            x0 = 0;
        }
        if (y0 < 0) {
            y0 = 0;
        }
        if (x1 > tile_grid_width) {
            x1 = tile_grid_width;
        }
        if (y1 > tile_grid_height) {
            y1 = tile_grid_height;
        }
        for (int ty = y0; ty < y1; ty++) {
            for (int tx = x0; tx < x1; tx++) {
                int cursor = entity_spatial_grid[ty][tx];
                while (cursor != -1) {
                    entity_bbox(entities[cursor], scratch_a);
                    if ((mask & entities[cursor][3]) == 0) {
                        cursor = (short) (entities[cursor][1] & 0xFFFF);
                    } else if (bbox_intersect(box, scratch_a)) {
                        entities[cursor][1] = entities[cursor][1] & 0xFFFF;
                        entities[cursor][1] = entities[cursor][1] | (short) head << 16 & 0xFFFF0000;
                        head = cursor;
                        cursor = (short) (entities[cursor][1] & 0xFFFF);
                    } else {
                        cursor = (short) (entities[cursor][1] & 0xFFFF);
                    }
                }
            }
        }
        return head;
    }

    /**
     * {@code a.a:([IZZ)I} — {@code edge_slide}: probe the sweep box's leading
     * edge against the tile grid — bit 1: the blocked span's centre lies past
     * the cell midpoint and the previous cell is clear (slide negative), bit
     * 2: the next cell is clear (slide positive).
     */
    public static int edge_slide(int[] box, boolean horizontal, boolean positive) {
        int slide = 0;
        int center_x = box[0] + box[2] >> 1;
        int center_y = box[1] + box[3] >> 1;
        int left = box[0] >> 12;
        int top = box[1] >> 12;
        int right = box[2] >> 12;
        int bottom = box[3] >> 12;
        if (left < 0) {
            left = 0;
        }
        if (top < 0) {
            top = 0;
        }
        if (right >= tile_grid_width) {
            right = tile_grid_width - 1;
        }
        if (bottom >= tile_grid_height) {
            bottom = tile_grid_height - 1;
        }
        int edge = 0;
        if (horizontal) {
            edge = positive ? right : left;
            for (int cell = top; cell <= bottom; ++cell) {
                if (GameCanvas.tile_walkable(edge, cell)) {
                    continue;
                }
                if (center_y < cell * 4096 + 2048) {
                    if (!GameCanvas.tile_walkable(edge, cell - 1)) {
                        continue;
                    }
                    slide |= 1;
                    continue;
                }
                if (!GameCanvas.tile_walkable(edge, cell + 1)) {
                    continue;
                }
                slide |= 2;
            }
        } else {
            edge = positive ? bottom : top;
            for (int cell = left; cell <= right; ++cell) {
                if (GameCanvas.tile_walkable(cell, edge)) {
                    continue;
                }
                if (center_x < cell * 4096 + 2048) {
                    if (!GameCanvas.tile_walkable(cell - 1, edge)) {
                        continue;
                    }
                    slide |= 1;
                    continue;
                }
                if (!GameCanvas.tile_walkable(cell + 1, edge)) {
                    continue;
                }
                slide |= 2;
            }
        }
        return slide;
    }

    /**
     * {@code a.a:([IIIII)I} — {@code axis_move}: the per-axis mover. Move
     * coordinate {@code coord_col} (4 x / 5 y) to {@code target}: reject a box
     * leaving the map or crossing an unwalkable tile (restoring the
     * coordinate), flag the pre-move box's leading-side neighbours, stop on a
     * blocking entity in the new box (a wall 0x8000 or a just-flagged
     * 0x200000 neighbour), and unflag the pre-move set. Returns -2 clear, -1
     * wall, else the blocking entity. {@code scratch_h} reads the STALE
     * {@code scratch_p} before the recompute — the retail scratch-alias quirk,
     * preserved.
     */
    public static int axis_move(int[] entity, int target, int coord_col, int mask, int axis) {
        int walk;
        int blocked = -2;
        int old_coord = entity[coord_col];
        entity_bbox(entity, scratch_o);
        scratch_h[0] = scratch_p[0] + scratch_p[2] >> 1;
        scratch_h[1] = scratch_p[1] + scratch_p[3] >> 1;
        entity[coord_col] = target;
        entity_bbox(entity, scratch_p);
        if (scratch_p[0] < 0
                || scratch_p[1] < 0
                || scratch_p[2] >= tile_grid_width * 4096
                || scratch_p[3] >= tile_grid_height * 4096) {
            entity[coord_col] = old_coord;
            return -1;
        }
        int left = scratch_p[0] >> 12;
        int top = scratch_p[1] >> 12;
        int right = scratch_p[2] >> 12;
        int bottom = scratch_p[3] >> 12;
        for (walk = left; walk <= right; ++walk) {
            for (int cell = top; cell <= bottom; ++cell) {
                if (GameCanvas.tile_walkable(walk, cell)) {
                    continue;
                }
                entity[coord_col] = old_coord;
                return -1;
            }
        }
        walk = scan_entities(scratch_o, mask);
        while (walk != -1) {
            bbox_center(entities[walk], scratch_b);
            if (old_coord < target && scratch_b[axis] <= scratch_h[axis]
                    || old_coord > target && scratch_b[axis] >= scratch_h[axis]) {
                int[] flagged = entities[walk];
                flagged[3] = flagged[3] | 0x200000;
            }
            walk = (short) ((entities[walk][1] & 0xFFFF0000) >> 16);
        }
        walk = scan_entities(scratch_p, mask);
        while (walk != -1
                && ((entities[walk][3] & 0x8000) != 0 || (entities[walk][3] & 0x200000) != 0)) {
            walk = (short) ((entities[walk][1] & 0xFFFF0000) >> 16);
        }
        if (walk != -1) {
            blocked = walk;
            entity[coord_col] = old_coord;
        }
        walk = scan_entities(scratch_o, mask);
        while (walk != -1) {
            int[] unflagged = entities[walk];
            unflagged[3] = unflagged[3] & 0xFFDFFFFF;
            walk = (short) ((entities[walk][1] & 0xFFFF0000) >> 16);
        }
        return blocked;
    }

    /**
     * {@code a.a:([IIII)I} — {@code move_entity}: the outer mover toward
     * fixed-point (x, y) under the flag mask. Immobile (col 3 bit 8 clear) and
     * no-op moves return -2. The mover unlinks from the spatial grid; a
     * single-axis move sweeps the grown box for wall-slide resolution (the
     * edge probe plus the blocking-entity centres steering the redirect, each
     * redirected axis re-aimed by the |delta|), a diagonal splits into both
     * axes; out-of-map relinks and returns -1; then the per-axis moves run,
     * the packed tile (col 0) refreshes, and the mover relinks. Returns the
     * first blocking entity, else -1 if any axis hit a wall, else -2.
     */
    public static int move_entity(int[] entity, int x, int y, int mask) {
        int result;
        if ((entity[3] & 8) == 0) {
            return -2;
        }
        int old_x = entity[4];
        int old_y = entity[5];
        if (old_x == x && old_y == y) {
            return -2;
        }
        boolean wall = false;
        int blocker = -1;
        unlink_entity(entity);
        boolean move_x = false;
        boolean move_y = false;
        if (old_x != x && old_y != y) {
            move_x = true;
            move_y = true;
        } else {
            int slide;
            result = 1;
            boolean slide_pos = true;
            boolean redirect = false;
            entity_bbox(entity, scratch_s);
            int walk = scan_entities(scratch_s, mask);
            while (walk != -1) {
                int[] flagged = entities[walk];
                flagged[3] = flagged[3] | 0x200000;
                walk = (short) ((entities[walk][1] & 0xFFFF0000) >> 16);
            }
            scratch_x[0] = scratch_s[0] + scratch_s[2] >> 1;
            scratch_x[1] = scratch_s[1] + scratch_s[3] >> 1;
            if (x != old_x) {
                if (x < old_x) {
                    scratch_s[0] = scratch_s[0] + (x - old_x);
                    slide = edge_slide(scratch_s, true, false);
                } else {
                    scratch_s[2] = scratch_s[2] + (x - old_x);
                    slide = edge_slide(scratch_s, true, true);
                }
                move_x = true;
            } else {
                if (y < old_y) {
                    scratch_s[1] = scratch_s[1] + (y - old_y);
                    slide = edge_slide(scratch_s, false, false);
                } else {
                    scratch_s[3] = scratch_s[3] + (y - old_y);
                    slide = edge_slide(scratch_s, false, true);
                }
                move_y = true;
            }
            switch (slide) {
                case 0: {
                    break;
                }
                case 1: {
                    redirect = true;
                    result = 0;
                    break;
                }
                case 2: {
                    redirect = true;
                    slide_pos = false;
                    break;
                }
                default: {
                    redirect = true;
                    result = 0;
                    slide_pos = false;
                }
            }
            walk = scan_entities(scratch_s, mask);
            if (walk != -1) {
                while (walk != -1) {
                    if ((entities[walk][3] & 0x200000) != 0) {
                        int[] unflagged = entities[walk];
                        unflagged[3] = unflagged[3] & 0xFFDFFFFF;
                        walk = (short) ((entities[walk][1] & 0xFFFF0000) >> 16);
                        continue;
                    }
                    if ((entities[walk][3] & 0x8000) != 0) {
                        walk = (short) ((entities[walk][1] & 0xFFFF0000) >> 16);
                        continue;
                    }
                    if ((entities[walk][3] & 0x1000) != 0 && (short) (entities[walk][8] & 0xFFFF) > 0) {
                        walk = (short) ((entities[walk][1] & 0xFFFF0000) >> 16);
                        continue;
                    }
                    redirect = true;
                    bbox_center(entities[walk], scratch_d);
                    if (move_x) {
                        if (scratch_d[1] > scratch_x[1]) {
                            result = 0;
                        } else {
                            slide_pos = false;
                        }
                    } else if (scratch_d[0] > scratch_x[0]) {
                        result = 0;
                    } else {
                        slide_pos = false;
                    }
                    walk = (short) ((entities[walk][1] & 0xFFFF0000) >> 16);
                }
            }
            if (redirect) {
                if (result != 0) {
                    if (move_x) {
                        move_x = false;
                        move_y = true;
                        y += Math.abs(x - old_x);
                        x = old_x;
                    } else {
                        move_x = true;
                        move_y = false;
                        x += Math.abs(y - old_y);
                        y = old_y;
                    }
                }
                if (slide_pos) {
                    if (move_x) {
                        move_x = false;
                        move_y = true;
                        y -= Math.abs(x - old_x);
                        x = old_x;
                    } else {
                        move_x = true;
                        move_y = false;
                        x -= Math.abs(y - old_y);
                        y = old_y;
                    }
                }
            }
        }
        if (x < 0 || y < 0 || x >= tile_grid_width * 4096 || y >= tile_grid_height * 4096) {
            link_entity(entity);
            return -1;
        }
        if (move_x) {
            result = axis_move(entity, x, 4, mask, 0);
            if (result == -1) {
                wall = true;
            } else if (result >= 0) {
                blocker = result;
            }
        }
        if (move_y) {
            result = axis_move(entity, y, 5, mask, 1);
            if (result == -1) {
                wall = true;
            } else if (result >= 0) {
                blocker = result;
            }
        }
        entity[0] = (short) (entity[4] >> 12) & 0xFFFF | (short) (entity[5] >> 12) << 16 & 0xFFFF0000;
        link_entity(entity);
        if (blocker != -1) {
            return blocker;
        }
        if (wall) {
            return -1;
        }
        return -2;
    }

    /**
     * {@code a.d:()V} — {@code cycle_menu_slot_back}: step the container tab
     * ({@code GameShell.container_tab}) back modulo 4; an empty landed slot
     * recurses to the previous stocked tab (via {@code first_occupied_q_slot})
     * or resets to 0 when the holder has nothing (retail resets to 0, not 3).
     * The menu-21 LEFT tab handler.
     */
    public static void cycle_menu_slot_back() {
        int base = resolve_container_slot_base(GameCanvas.interaction_target_id, null);
        --GameShell.container_tab;
        if (GameShell.container_tab < 0) {
            GameShell.container_tab = 3;
        }
        if ((short) ((GameCanvas.container_contents[base + GameShell.container_tab] & 0xFFFF0000)
                        >> 16)
                <= 0) {
            if (first_occupied_q_slot() >= 0) {
                cycle_menu_slot_back();
            } else {
                GameShell.container_tab = 0;
            }
        }
    }

    /**
     * {@code a.g:()V} — {@code cycle_menu_slot_forward}: the RIGHT twin of
     * {@code cycle_menu_slot_back} — step forward modulo 4 with the same
     * empty-slot recursion.
     */
    public static void cycle_menu_slot_forward() {
        int base = resolve_container_slot_base(GameCanvas.interaction_target_id, null);
        ++GameShell.container_tab;
        if (GameShell.container_tab >= 4) {
            GameShell.container_tab = 0;
        }
        if ((short) ((GameCanvas.container_contents[base + GameShell.container_tab] & 0xFFFF0000)
                        >> 16)
                <= 0) {
            if (first_occupied_q_slot() >= 0) {
                cycle_menu_slot_forward();
            } else {
                GameShell.container_tab = 0;
            }
        }
    }

    // =======================================================================
    // The procedural overworld generator (batch 9) — try_load_map's pipeline.
    // =======================================================================

    /** {@code a.a:[[B} — {@code gen_cells}: the terrain-cell grid. */
    public static byte[][] gen_cells;

    /** {@code a.b:[[B} — {@code gen_cells_swap}: the automata swap buffer. */
    public static byte[][] gen_cells_swap;

    /** {@code a.e:[[I} — {@code gen_tiles}: the baked tile grid ({@code tile_map = gen_tiles}). */
    public static int[][] gen_tiles;

    /** {@code a.w:[I} — {@code gen_pick_scratch}: the candidate/pick list. */
    public static int[] gen_pick_scratch;

    /** {@code a.a:[[[I} — {@code template_grids}: the preloaded ≥53 d-pack template grids. */
    public static int[][][] template_grids;

    /** {@code a.b:[[[I} — {@code template_exits}: each template's saved exit rows. */
    public static int[][][] template_exits;

    /** {@code a.x:I} — {@code gen_cross_x}: the river/road centre crossing X. */
    public static int gen_cross_x;

    /** {@code a.o:I} — {@code gen_cross_y}: the river/road centre crossing Y. */
    public static int gen_cross_y;

    /** {@code a.z:I} — the NORTH edge entry X. */
    public static int gen_north_x;

    /** {@code a.y:I} — the NORTH edge entry Y. */
    public static int gen_north_y;

    /** {@code a.O:I} — the EAST edge entry X. */
    public static int gen_east_x;

    /** {@code a.G:I} — the EAST edge entry Y. */
    public static int gen_east_y;

    /** {@code a.f:I} — the SOUTH edge entry X. */
    public static int gen_south_x;

    /** {@code a.H:I} — the SOUTH edge entry Y. */
    public static int gen_south_y;

    /** {@code a.A:I} — the WEST edge entry X. */
    public static int gen_west_x;

    /** {@code a.q:I} — the WEST edge entry Y. */
    public static int gen_west_y;

    /** {@code a.v:I} — the generated map's player spawn tile X. */
    public static int gen_spawn_x;

    /** {@code a.M:I} — the generated map's player spawn tile Y. */
    public static int gen_spawn_y;

    /** {@code a.L:I} — the generated grid width (32). */
    public static int gen_w;

    /** {@code a.I:I} — the generated grid height (32). */
    public static int gen_h;

    /** {@code a.m:I} — the stitched exit-row count. */
    public static int gen_exit_count;

    /** {@code a.f:[[I} — {@code gen_exit_rows}: the exit build list (nulled after the commit). */
    public static int[][] gen_exit_rows;

    /** {@code a.k:I} — placement capacity for category 0. */
    public static int gen_cap_cat0;

    /** {@code a.g:I} — placement capacity for category 1. */
    public static int gen_cap_cat1;

    /** {@code a.u:I} — placement capacity for object rows. */
    public static int gen_cap_objects;

    /** {@code a.t:I} — placement capacity for category 2. */
    public static int gen_cap_cat2;

    /** {@code a.C:I} — {@code gen_town_terrain}: the town terrain id (3/9/11 by kind). */
    public static int gen_town_terrain;

    /** {@code a.w:I} — the chosen 10×10 town corner X (-1 none). */
    public static int gen_town_x;

    /** {@code a.h:I} — the chosen 10×10 town corner Y (-1 none). */
    public static int gen_town_y;

    /** {@code a.D:I} — the creature-scatter cursor. */
    public static int gen_scatter_cursor;

    /** {@code a.a:(IIII)I} — {@code count_neighbors}: the i4-valued cells in the clamped (i5|1)-shaped box. */
    public static int count_neighbors(int x, int y, int value, int shape) {
        int top = y - (shape >> 1) - 1;
        int right = x + (shape >> 1) + 1;
        int bottom = y + (shape >> 1) + 1;
        int count = 0;
        for (int px = x - (shape >> 1) - 1; px <= right; ++px) {
            for (int py = top; py <= bottom; ++py) {
                int cx = px;
                int cy = py;
                if ((shape & 1) != 0 || cx == x || cy == y) {
                    if (cx < 0) {
                        cx = 0;
                    }
                    if (cx >= gen_cells[0].length) {
                        cx = gen_cells[0].length - 1;
                    }
                    if (cy < 0) {
                        cy = 0;
                    }
                    if (cy >= gen_cells.length) {
                        cy = gen_cells.length - 1;
                    }
                    if (gen_cells[cy][cx] == value) {
                        ++count;
                    }
                }
            }
        }
        return count;
    }

    /** {@code a.c:(II)I} — {@code cell_at}: the effective cell (+1 when the 3×3 box is uniform). */
    public static int cell_at(int x, int y) {
        int value = gen_cells[y][x];
        if (count_neighbors(x, y, value, 1) == 9) {
            ++value;
        }
        return value;
    }

    /** {@code a.a:(III)I} — {@code edge_form_of}: the 4-bit edge form against {@code value}. */
    public static int edge_form_of(int x, int y, int value) {
        int form = 0;
        if (x == 0 || cell_at(x - 1, y) == value || (cell_at(x - 1, y) & -2) == value) {
            form = 1;
        }
        if (y == 0 || cell_at(x, y - 1) == value || (cell_at(x, y - 1) & -2) == value) {
            form |= 2;
        }
        if (x == gen_cells[0].length - 1
                || cell_at(x + 1, y) == value
                || (cell_at(x + 1, y) & -2) == value) {
            form |= 4;
        }
        if (y == gen_cells.length - 1
                || cell_at(x, y + 1) == value
                || (cell_at(x, y + 1) & -2) == value) {
            form |= 8;
        }
        return form;
    }

    /** {@code a.d:(II)I} — {@code edge_form}. */
    public static int edge_form(int x, int y) {
        return edge_form_of(x, y, cell_at(x, y));
    }

    /** {@code a.b:(III)I} — {@code corner_form_of}: the 4-bit corner form (borders fold). */
    public static int corner_form_of(int x, int y, int value) {
        int form = 0;
        if (x == 0) {
            form = 9;
        } else {
            if (y == 0
                    || cell_at(x - 1, y - 1) == value
                    || (cell_at(x - 1, y - 1) & -2) == value) {
                form = 1;
            }
            if (y == gen_cells.length - 1
                    || cell_at(x - 1, y + 1) == value
                    || (cell_at(x - 1, y + 1) & -2) == value) {
                form |= 8;
            }
        }
        if (x == gen_cells[0].length - 1) {
            form = form | 2 | 4;
        } else {
            if (y == 0
                    || cell_at(x + 1, y - 1) == value
                    || (cell_at(x + 1, y - 1) & -2) == value) {
                form |= 2;
            }
            if (y == gen_cells.length - 1
                    || cell_at(x + 1, y + 1) == value
                    || (cell_at(x + 1, y + 1) & -2) == value) {
                form |= 4;
            }
        }
        return form;
    }

    /** {@code a.e:(II)I} — {@code corner_form}. */
    public static int corner_form(int x, int y) {
        return corner_form_of(x, y, cell_at(x, y));
    }

    /** {@code a.a:(IIIIIIIII)V} — {@code automata_grow}: the two-phase cellular grow. */
    public static void automata_grow(
            int from, int seed, int to, int shape1, int need1, int shape2, int need2, int odds,
            int passes) {
        for (int y = 0; y < gen_cells.length; ++y) {
            for (int x = 0; x < gen_cells[0].length; ++x) {
                if (gen_cells[y][x] != from) {
                    gen_cells_swap[y][x] = gen_cells[y][x];
                } else if (count_neighbors(x, y, seed, shape1) >= need1) {
                    gen_cells_swap[y][x] = (byte) to;
                } else {
                    gen_cells_swap[y][x] = (byte) from;
                }
            }
        }
        byte[][] swap = gen_cells;
        gen_cells = gen_cells_swap;
        gen_cells_swap = swap;
        for (int pass = 0; pass < passes; ++pass) {
            for (int y = 0; y < gen_cells.length; ++y) {
                for (int x = 0; x < gen_cells[0].length; ++x) {
                    if (gen_cells[y][x] != from) {
                        gen_cells_swap[y][x] = gen_cells[y][x];
                    } else if (count_neighbors(x, y, to, shape2) >= need2
                            && GameShell.random_below(odds) == 0) {
                        gen_cells_swap[y][x] = (byte) to;
                    } else {
                        gen_cells_swap[y][x] = (byte) from;
                    }
                }
            }
            byte[][] swap2 = gen_cells;
            gen_cells = gen_cells_swap;
            gen_cells_swap = swap2;
        }
    }

    /** {@code a.a:(II)V} — {@code replace_cells}. */
    public static void replace_cells(int to, int from) {
        for (int y = 0; y < gen_cells.length; ++y) {
            for (int x = 0; x < gen_cells[0].length; ++x) {
                if (gen_cells[y][x] == from) {
                    gen_cells[y][x] = (byte) to;
                }
            }
        }
    }

    /** {@code a.d:(II)V} — {@code erode_edges}: rewrite dangling {@code from} edges to {@code to}. */
    public static void erode_edges(int to, int from) {
        boolean changed = true;
        while (changed) {
            changed = false;
            for (int y = 0; y < gen_cells.length; ++y) {
                for (int x = 0; x < gen_cells[0].length; ++x) {
                    int value = cell_at(x, y);
                    if (value == from
                            && autotile_neighbor_map[autotile_variants[value * 6 + 4]][(edge_form(x, y) << 1) + 1]
                                    == 3) {
                        gen_cells[y][x] = (byte) to;
                        changed = true;
                    }
                }
            }
        }
    }

    /** {@code a.e:(II)V} — {@code seed_random_cells}. */
    public static void seed_random_cells(int value, int count) {
        for (int i = 0; i < count; ++i) {
            gen_cells[GameShell.random_below(gen_cells.length)][
                    GameShell.random_below(gen_cells[0].length)] = (byte) value;
        }
    }

    /** {@code a.c:(Z)V} — {@code carve_river}: the wandering 1-3 wide value-4 band. */
    public static void carve_river(boolean vertical) {
        int length = vertical ? gen_cells.length : gen_cells[0].length;
        int length2 = vertical ? gen_cells[0].length : gen_cells.length;
        int width = 1 + GameShell.random_below(3);
        int track = GameShell.random_below(length >> 1) + (length >> 2);
        if (vertical) {
            gen_west_x = 1;
            gen_west_y = track;
        } else {
            gen_north_x = track;
            gen_north_y = 1;
        }
        for (int i = 0; i < length2; ++i) {
            if (i == (length2 >> 1)) {
                if (vertical) {
                    gen_cross_x = i;
                    gen_cross_y = track;
                } else {
                    gen_cross_x = track;
                    gen_cross_y = i;
                }
            }
            if (vertical) {
                for (int j = 0; j < width; ++j) {
                    gen_cells[track - 1 + j][i] = 4;
                }
            } else {
                for (int j = 0; j < width; ++j) {
                    gen_cells[i][track - 1 + j] = 4;
                }
            }
            int drift = 1 - GameShell.random_below(3);
            if (track + drift >= (length >> 2) && track + drift < length - (length >> 2)) {
                track += drift;
            }
            int spread = 1 - GameShell.random_below(3);
            if (width + spread >= 1 && width + spread <= 3) {
                width += spread;
            }
        }
        if (vertical) {
            gen_east_x = gen_cells[0].length - 2;
            gen_east_y = track;
        } else {
            gen_south_x = track;
            gen_south_y = gen_cells.length - 2;
        }
    }

    /** {@code a.a:(Z)V} — {@code carve_road}: the wandering 3-4 wide value-12 band. */
    public static void carve_road(boolean vertical) {
        int length = vertical ? gen_cells.length : gen_cells[0].length;
        int length2 = vertical ? gen_cells[0].length : gen_cells.length;
        int width = 3;
        int start = GameShell.random_below(length >> 1) + (length >> 2);
        int track = start;
        int held = start;
        if (vertical) {
            gen_west_x = 1;
            gen_west_y = track;
        } else {
            gen_north_x = track;
            gen_north_y = 1;
        }
        for (int i = 0; i < length2; ++i) {
            if (vertical) {
                for (int j = 0; j < width; ++j) {
                    gen_cells[track - 1 + j][i] = 12;
                }
                gen_cells[held - 1][i] = 12;
                gen_cells[held - 1 + width - 1][i] = 12;
            } else {
                for (int j = 0; j < width; ++j) {
                    gen_cells[i][track - 1 + j] = 12;
                }
                gen_cells[i][held - 1] = 12;
                gen_cells[i][held - 1 + width - 1] = 12;
            }
            if ((i & 1) == 0) {
                held = track;
                if ((i & 2) == 0) {
                    int drift = 1 - GameShell.random_below(3);
                    if (track + drift >= (length >> 2) && track + drift < length - (length >> 2)) {
                        track += drift;
                    }
                    int spread = 1 - GameShell.random_below(3);
                    if (width + spread >= 3 && width + spread <= 4) {
                        width += spread;
                    }
                }
            }
        }
    }

    /** {@code a.j:()V} — {@code stamp_border}: the value-14 border wall (private in retail). */
    public static void stamp_border() {
        for (int y = 0; y < gen_cells.length; ++y) {
            gen_cells[y][0] = 14;
            gen_cells[y][gen_cells[0].length - 1] = 14;
        }
        for (int x = 0; x < gen_cells[0].length; ++x) {
            gen_cells[0][x] = 14;
            gen_cells[gen_cells.length - 1][x] = 14;
        }
    }

    /** {@code a.a:(III)V} — {@code carve_terrain}: the carve driver. */
    public static void carve_terrain(int entry, int kind, int variant) {
        int strength =
                GameShell.random_below(((gen_cells.length + gen_cells[0].length) >> 1) >> 4) + 1;
        if (variant != 0) {
            int length;
            if (variant == 1) {
                length = gen_cells[0].length >> 4;
                carve_river(true);
            } else {
                length = gen_cells.length >> 4;
                carve_river(false);
            }
            automata_grow(0, 4, 4, 0, 1, 0, 1, 1, 0);
            automata_grow(0, 4, 2, 0, 1, 0, 1, 2, length);
        } else {
            if (kind == 0) {
                seed_random_cells(
                        6,
                        GameShell.random_below((gen_cells.length * gen_cells[0].length) >> 7) + 1);
                automata_grow(0, 6, 6, 0, 1, 0, 1, 2, strength);
                seed_random_cells(
                        2,
                        GameShell.random_below((gen_cells.length * gen_cells[0].length) >> 7) + 1);
                automata_grow(0, 2, 2, 0, 1, 0, 1, 2, strength);
            }
            if (GameShell.random_below(6) == 0) {
                if (entry == 0 || entry == 2) {
                    carve_road(true);
                } else {
                    carve_road(false);
                }
            }
        }
        switch (kind) {
            case 0: {
                replace_cells(2, 0);
                break;
            }
            case 1: {
                replace_cells(8, 0);
            }
        }
        erode_edges(2, 8);
        erode_edges(2, 4);
    }

    /** {@code a.c:()V} — {@code bake_tiles}: the LUT tile bake + the walk/block bits. */
    public static void bake_tiles() {
        for (int x = 0; x < gen_cells[0].length; ++x) {
            for (int y = 0; y < gen_cells.length; ++y) {
                int value = cell_at(x, y);
                int form = edge_form(x, y);
                byte lut_row = autotile_variants[value * 6 + 4];
                gen_tiles[y][x] = (((short) (autotile_variants[value * 6 + autotile_neighbor_map[lut_row][(form << 1) + 1]]
                                        | (((form != 15 || autotile_variants[value * 6 + 5] == 0)
                                                        ? autotile_neighbor_map[lut_row][form << 1]
                                                        : autotile_corner_map[corner_form(x, y) ^ 15])
                                                << 8)))
                                & 0xFFFF)
                        | (-1 << 16 & 0xFFFF0000);
                if (value == 0 || value == 1) {
                    gen_tiles[y][x] &= 0xFFFF7FFF;
                    gen_tiles[y][x] |= Integer.MIN_VALUE;
                } else {
                    gen_tiles[y][x] |= 0x8000;
                    gen_tiles[y][x] &= Integer.MAX_VALUE;
                }
            }
        }
    }

    /** {@code a.d:(I)V} — {@code stamp_town}: the all-C 10×10 corner pick + 14-flatten. */
    public static void stamp_town(int kind) {
        gen_town_x = -1;
        gen_town_y = -1;
        switch (kind) {
            case 0: {
                gen_town_terrain = 3;
                break;
            }
            case 1: {
                gen_town_terrain = 9;
                break;
            }
            case 2: {
                gen_town_terrain = 11;
                break;
            }
            default: {
                return;
            }
        }
        int found = 0;
        int left = gen_cells[0].length >> 2;
        int right = gen_cells[0].length - (gen_cells[0].length >> 2);
        int top = gen_cells.length >> 2;
        int bottom = gen_cells.length - (gen_cells.length >> 2);
        for (int x = left; x < right - 10; ++x) {
            for (int y = top; y < bottom - 10; ++y) {
                boolean uniform = true;
                scan:
                for (int dx = 0; dx < 10; ++dx) {
                    for (int dy = 0; dy < 10; ++dy) {
                        if (cell_at(x + dx, y + dy) != gen_town_terrain) {
                            uniform = false;
                            break scan;
                        }
                    }
                }
                if (uniform) {
                    gen_pick_scratch[found++] = (short) x & 0xFFFF | (short) y << 16 & 0xFFFF0000;
                }
            }
        }
        if (found == 0) {
            return;
        }
        int pick = GameShell.random_below(found);
        gen_town_x = (short) (gen_pick_scratch[pick] & 0xFFFF);
        gen_town_y = (short) ((gen_pick_scratch[pick] & 0xFFFF0000) >> 16);
        for (int x = gen_town_x; x < gen_town_x + 10; ++x) {
            for (int y = gen_town_y; y < gen_town_y + 10; ++y) {
                gen_cells[x][y] = 14;
            }
        }
    }

    /** {@code a.a:(II)I} — {@code nearest_walkable}: the growing 15-radius box scan, packed, or -1. */
    public static int nearest_walkable(int x, int y) {
        for (int radius = 0; radius < 15; ++radius) {
            for (int py = y - radius; py <= y + radius; ++py) {
                for (int px = x - radius; px <= x + radius; ++px) {
                    if (px >= 0
                            && px < gen_tiles[0].length
                            && py >= 0
                            && py < gen_tiles.length
                            && (gen_tiles[py][px] & 0x8000) != 0
                            && (gen_tiles[py][px] & Integer.MIN_VALUE) == 0) {
                        return (short) px & 0xFFFF | (short) py << 16 & 0xFFFF0000;
                    }
                }
            }
        }
        return -1;
    }


    /** {@code a.a:()V} — {@code reset_world_nav_caches}: null the generator grids, templates, and party tables. */
    public static void reset_world_nav_caches() {
        gen_cells = null;
        gen_cells_swap = null;
        gen_tiles = null;
        gen_pick_scratch = null;
        template_grids = null;
        template_exits = null;
        party_kinds = null;
        party_group_sizes = null;
        party_candidate_counts = null;
        party_candidates = null;
        System.gc();
    }

    /** {@code a.a:(I)I} — {@code scatter_walkable}: distinct walkable picks (blocked after), shrinking the ask. */
    public static int scatter_walkable(int want) {
        while (true) {
            int placed = 0;
            while (placed < want) {
                gen_pick_scratch[gen_scatter_cursor + placed] = nearest_walkable(
                        GameShell.random_below(gen_w >> 1) + (gen_w >> 2),
                        GameShell.random_below(gen_h >> 1) + (gen_h >> 2));
                if (gen_pick_scratch[gen_scatter_cursor + placed] == -1) {
                    break;
                }
                int[] row = gen_tiles[
                        (short) ((gen_pick_scratch[gen_scatter_cursor + placed] & 0xFFFF0000) >> 16)];
                short px = (short) (gen_pick_scratch[gen_scatter_cursor + placed] & 0xFFFF);
                row[px] = row[px] & 0xFFFF7FFF;
                ++placed;
            }
            for (int i = 0; i < placed; ++i) {
                int[] row = gen_tiles[
                        (short) ((gen_pick_scratch[gen_scatter_cursor + i] & 0xFFFF0000) >> 16)];
                short px = (short) (gen_pick_scratch[gen_scatter_cursor + i] & 0xFFFF);
                row[px] = row[px] | 0x8000;
            }
            if (placed == want) {
                break;
            }
            --want;
        }
        for (int i = 0; i < want; ++i) {
            int[] row = gen_tiles[
                    (short) ((gen_pick_scratch[gen_scatter_cursor + i] & 0xFFFF0000) >> 16)];
            short px = (short) (gen_pick_scratch[gen_scatter_cursor + i] & 0xFFFF);
            row[px] = row[px] | Integer.MIN_VALUE;
        }
        return want;
    }

    /** {@code a.b:(Z)V} — {@code spawn_wilderness_creatures}: the party spawn over the scatter. */
    public static void spawn_wilderness_creatures(boolean crossing) {
        if (GameCanvas.npc_defs.length == 0) {
            GameCanvas.npc_entities = new int[0][0];
            return;
        }
        gen_scatter_cursor = 0;
        for (int kind = 0; kind < party_kind_count; ++kind) {
            party_group_sizes[kind] = scatter_walkable(party_group_sizes[kind]);
            gen_scatter_cursor += party_group_sizes[kind];
        }
        GameCanvas.npc_entities = new int[gen_scatter_cursor][32];
        gen_scatter_cursor = 0;
        for (int kind = 0; kind < party_kind_count; ++kind) {
            for (int n = 0; n < party_group_sizes[kind]; ++n) {
                int def = party_candidates[kind][GameShell.random_below(party_candidate_counts[kind])];
                int slot = gen_scatter_cursor;
                int tile = gen_pick_scratch[gen_scatter_cursor++];
                int[] row = GameCanvas.npc_entities[slot];
                row[0] = tile;
                row[1] = -1;
                row[2] = -1;
                row[3] = 0;
                row[4] = ((short) (tile & 0xFFFF) << 12) + 2048;
                row[5] = ((short) ((tile & 0xFFFF0000) >> 16) << 12) + 2048;
                row[6] = 0;
                row[7] = 0;
                row[8] = 0;
                row[9] = 0;
                row[10] = 0;
                row[11] = def;
                row[12] = (short) GameCanvas.npc_defs[def][6] & 0xFFFF
                        | (short) GameCanvas.npc_defs[def][6] << 16 & 0xFFFF0000;
                row[13] = 0;
                row[14] = -1;
                row[15] = -1;
                row[17] = -1;
                row[18] = -1;
                row[20] = -1;
                row[21] = -1;
                row[22] = -1;
                row[24] = -1;
                row[19] = GameCanvas.creature_init(slot);
                gen_cap_cat0 += 2;
                gen_cap_cat1 += 2;
                gen_cap_objects += 4;
                gen_cap_cat2 += 2;
                ++tally_c;
            }
        }
    }

    /** {@code a.c:(I)V} — {@code pick_spawn}: the entry-edge spawn pick + the creature spawn. */
    public static void pick_spawn(int entry) {
        boolean crossing = false;
        int pick;
        switch (entry) {
            case 0: {
                pick = nearest_walkable(gen_north_x, gen_north_y + 2);
                break;
            }
            case 1: {
                pick = nearest_walkable(gen_east_x - 2, gen_east_y);
                break;
            }
            case 2: {
                pick = nearest_walkable(gen_south_x, gen_south_y - 2);
                break;
            }
            case 4: {
                pick = nearest_walkable(gen_cross_x, gen_cross_y);
                crossing = true;
                break;
            }
            default: {
                pick = nearest_walkable(gen_west_x + 2, gen_west_y);
            }
        }
        if (pick != -1) {
            gen_spawn_x = (short) (pick & 0xFFFF);
            gen_spawn_y = (short) ((pick & 0xFFFF0000) >> 16);
        } else {
            boolean found = false;
            scan:
            for (int y = 0; y < gen_tiles.length; ++y) {
                for (int x = 0; x < gen_tiles[0].length; ++x) {
                    if ((gen_tiles[y][x] & 0x8000) != 0
                            && (gen_tiles[y][x] & Integer.MIN_VALUE) == 0) {
                        gen_spawn_x = x;
                        gen_spawn_y = y;
                        found = true;
                        break scan;
                    }
                }
            }
            if (!found) {
                for (int y = 0; y < gen_tiles.length; ++y) {
                    for (int x = 0; x < gen_tiles[0].length; ++x) {
                        gen_tiles[y][x] = 0xFFFF0000;
                        gen_tiles[y][x] |= 0x8000;
                        gen_tiles[y][x] &= Integer.MAX_VALUE;
                    }
                }
                gen_spawn_x = gen_tiles[0].length >> 1;
                gen_spawn_y = gen_tiles.length >> 1;
                GameCanvas.placement_exits = new int[0][0];
            }
        }
        gen_tiles[gen_spawn_y][gen_spawn_x] |= Integer.MIN_VALUE;
        spawn_wilderness_creatures(crossing);
    }

    /** {@code a.n:()V} — {@code reopen_spawn_tiles}. */
    public static void reopen_spawn_tiles() {
        gen_tiles[gen_spawn_y][gen_spawn_x] |= 0x8000;
        for (int i = 0; i < GameCanvas.npc_entities.length; ++i) {
            int[] row = gen_tiles[(short) ((GameCanvas.npc_entities[i][0] & 0xFFFF0000) >> 16)];
            short px = (short) (GameCanvas.npc_entities[i][0] & 0xFFFF);
            row[px] = row[px] | 0x8000;
        }
    }

    /** {@code a.k:()V} — {@code stitch_templates}: blit the preloaded templates + re-base their exits. */
    public static void stitch_templates() {
        if (template_grids == null || template_exits == null) {
            GameCanvas.placement_exits = new int[0][0];
            return;
        }
        int base = 0;
        for (int family = 0; family < template_counts.length; ++family) {
            for (int column = 0; column < template_counts[family].length; ++column) {
                if (column == 0 && (family ^ 1) != gen_town_terrain) {
                    base += template_counts[family][column];
                } else if (template_counts[family][column] != 0) {
                    do {
                        int pick = base + GameShell.random_below(template_counts[family][column]);
                        if (pick < 0 || pick >= template_grids.length) {
                            break;
                        }
                        int tw = template_grids[pick][0].length;
                        int th = template_grids[pick].length;
                        int ax = GameShell.random_below(gen_cells[0].length - tw);
                        int ay = GameShell.random_below(gen_cells.length - th);
                        int anchors = 0;
                        if (column != 0) {
                            anchors = 0;
                            outer:
                            for (int sx = 0; sx < gen_cells[0].length - tw; ++sx) {
                                for (int sy = 0; sy < gen_cells.length - th; ++sy) {
                                    boolean uniform = true;
                                    scan:
                                    for (int dx = 0; dx < tw; ++dx) {
                                        for (int dy = 0; dy < th; ++dy) {
                                            int value = cell_at(ax + dx, ay + dy);
                                            if ((((family ^ 1) & 1) != 0 && value != (family ^ 1))
                                                    || (((family ^ 1) & 1) == 0
                                                            && (value & -2) != (family ^ 1))) {
                                                uniform = false;
                                                break scan;
                                            }
                                        }
                                    }
                                    if (uniform) {
                                        gen_pick_scratch[anchors] = (short) ax & 0xFFFF
                                                | (short) ay << 16 & 0xFFFF0000;
                                        ++anchors;
                                        break outer;
                                    }
                                    ay = (ay + 1) % (gen_cells.length - th);
                                }
                                ax = (ax + 1) % (gen_cells[0].length - tw);
                            }
                        } else if (gen_town_x != -1 && gen_town_y != -1) {
                            gen_pick_scratch[0] = (short) gen_town_x & 0xFFFF
                                    | (short) gen_town_y << 16 & 0xFFFF0000;
                            anchors = 1;
                        }
                        if (anchors == 0) {
                            break;
                        }
                        int at = gen_pick_scratch[GameShell.random_below(anchors)];
                        short bx = (short) (at & 0xFFFF);
                        short by = (short) ((at & 0xFFFF0000) >> 16);
                        for (int dx = 0; dx < tw; ++dx) {
                            for (int dy = 0; dy < th; ++dy) {
                                int px = bx + dx;
                                int py = by + dy;
                                if ((template_grids[pick][dy][dx] & 0x8000) == 0) {
                                    int[] row = gen_tiles[py];
                                    row[px] = row[px] & 0xFFFF7FFF;
                                }
                                boolean over = false;
                                int low = (short) (gen_tiles[py][px] & 0xFFFF);
                                int high = (short) ((gen_tiles[py][px] & 0xFFFF0000) >> 16);
                                if ((byte) (template_grids[pick][dy][dx] & 0xFF) != -1) {
                                    low = template_grids[pick][dy][dx] & 0xFFFF;
                                    over = true;
                                }
                                if ((byte) ((template_grids[pick][dy][dx] >> 16) & 0xFF) != -1) {
                                    high = template_grids[pick][dy][dx] >> 16;
                                    over = true;
                                }
                                if (over) {
                                    gen_tiles[py][px] = (short) low & 0xFFFF
                                            | (short) high << 16 & 0xFFFF0000;
                                    int[] row = gen_tiles[py];
                                    row[px] = row[px] | Integer.MIN_VALUE;
                                }
                                gen_cells[py][px] = 14;
                            }
                        }
                        for (int i = 0;
                                i < template_exits[pick].length && gen_exit_count != gen_exit_rows.length;
                                ++i) {
                            for (int k = 0; k < template_exits[pick][i].length; ++k) {
                                gen_exit_rows[gen_exit_count][k] = template_exits[pick][i][k];
                            }
                            gen_exit_rows[gen_exit_count][0] = (short) ((short) (template_exits[pick][i][0] & 0xFFFF) + bx)
                                    & 0xFFFF
                                    | (short) ((short) ((template_exits[pick][i][0] & 0xFFFF0000) >> 16) + by)
                                            << 16
                                            & 0xFFFF0000;
                            if ((byte) (gen_exit_rows[gen_exit_count][8] & 0xFF) == 4
                                    || (byte) (gen_exit_rows[gen_exit_count][8] & 0xFF) == 8) {
                                gen_cap_cat0 += 2;
                                gen_cap_cat1 += 2;
                                gen_cap_objects += 5;
                                gen_cap_cat2 += 2;
                            }
                            ++gen_exit_count;
                        }
                    } while (column != 0);
                    base += template_counts[family][column];
                }
            }
        }
        GameCanvas.placement_exits = new int[gen_exit_count][11];
        for (int i = 0; i < gen_exit_count; ++i) {
            for (int k = 0; k < 11; ++k) {
                GameCanvas.placement_exits[i][k] = gen_exit_rows[i][k];
            }
        }
        gen_exit_rows = null;
    }

    /** {@code a.h:()V} — {@code stock_exits}: doors + the four budgeted shop stockers. */
    public static void stock_exits() {
        departed_level = 0;
        for (int i = 0; i < GameCanvas.placement_exits.length; ++i) {
            byte kind = (byte) (GameCanvas.placement_exits[i][8] & 0xFF);
            if (kind <= 0) {
                continue;
            }
            if (tally_e >= 30) {
                GameCanvas.placement_exits[i][8] = 0;
                continue;
            }
            switch (kind) {
                case 4: {
                    int[] door = GameCanvas.placement_exits[i];
                    door[8] = door[8] & 0xFF00FFFF;
                    int[] door2 = GameCanvas.placement_exits[i];
                    door2[8] = door2[8] | 0xFF0000;
                    int face = GameShell.random_below(6);
                    int[] door3 = GameCanvas.placement_exits[i];
                    door3[8] = door3[8] & 0xFFFFFF;
                    int[] door4 = GameCanvas.placement_exits[i];
                    door4[8] = door4[8] | (byte) face << 24 & 0xFF000000;
                    int mask = GameCanvas.random_door_mask(face);
                    int[] door5 = GameCanvas.placement_exits[i];
                    door5[9] = door5[9] & 0xFFFF;
                    int[] door6 = GameCanvas.placement_exits[i];
                    door6[9] = door6[9] | (short) mask << 16 & 0xFFFF0000;
                    int[] door7 = GameCanvas.placement_exits[i];
                    door7[8] = door7[8] & 0xFFFF00FF;
                    int[] door8 = GameCanvas.placement_exits[i];
                    door8[8] = door8[8] | (byte) tally_e << 8 & 0xFF00;
                    tally_e += 2;
                    break;
                }
                case 8: {
                    break;
                }
                default: {
                    continue;
                }
            }
            if (kind == 8 && GameShell.random_below(2) != 0) {
                GameCanvas.placement_exits[i][8] = 0;
                continue;
            }
            ++tally_c;
            int budget = GameCanvas.player_state[17] / 5 + GameCanvas.def_r[0][4];
            if (budget > 2500) {
                budget = 2500;
            }
            for (int pass = 0; pass < 4; ++pass) {
                int[][] defs = null;
                int[][] table = null;
                int odds = -1;
                int plain_odds = -1;
                int magic_odds = -1;
                int always = -1;
                int limit = -1;
                byte cost_col = -1;
                byte count_col = -1;
                int flag = 0;
                boolean category = false;
                int forced = -1;
                switch (pass) {
                    case 0: {
                        table = GameCanvas.placement_category_0;
                        defs = GameCanvas.def_e;
                        odds = 10;
                        plain_odds = 10;
                        magic_odds = 12;
                        always = 0;
                        limit = 2;
                        cost_col = 4;
                        flag = 0x40;
                        category = true;
                        break;
                    }
                    case 1: {
                        table = GameCanvas.placement_category_1;
                        defs = GameCanvas.def_p;
                        odds = 10;
                        plain_odds = 10;
                        magic_odds = 12;
                        always = 0;
                        limit = 2;
                        cost_col = 4;
                        flag = 0x80;
                        category = true;
                        break;
                    }
                    case 2: {
                        table = GameCanvas.placement_category_2;
                        defs = GameCanvas.def_h;
                        odds = 10;
                        plain_odds = 10;
                        magic_odds = 12;
                        always = 0;
                        limit = 2;
                        cost_col = 4;
                        flag = 0x2000;
                        category = true;
                        break;
                    }
                    case 3: {
                        table = GameCanvas.placement_objects;
                        defs = GameCanvas.def_r;
                        odds = 10;
                        always = 1;
                        limit = 5;
                        cost_col = 4;
                        count_col = 6;
                        flag = 0x100;
                        forced = 0;
                        category = false;
                    }
                }
                for (int n = 0; n < limit; ++n) {
                    if (n >= always && GameShell.random_below(odds) != 0) {
                        continue;
                    }
                    boolean plain = plain_odds != -1 && GameShell.random_below(plain_odds) == 0;
                    boolean magic = magic_odds != -1 && plain && GameShell.random_below(magic_odds) == 0;
                    int chosen = -1;
                    int chosen_magic = -1;
                    int plain_count = 0;
                    int magic_count = 0;
                    for (int d = 0; d < defs.length; ++d) {
                        if (defs[d][cost_col] <= budget) {
                            if (plain_odds == -1 || magic_odds == -1) {
                                ++plain_count;
                            } else if ((defs[d][3] & 1) != 0) {
                                ++magic_count;
                            } else {
                                ++plain_count;
                            }
                        }
                    }
                    if (plain_count == 0) {
                        break;
                    }
                    int magic_pick = GameShell.random_below(magic_count);
                    int plain_pick = GameShell.random_below(plain_count);
                    int seen_magic = 0;
                    int seen_plain = 0;
                    for (int d = 0; d < defs.length; ++d) {
                        if (defs[d][cost_col] <= budget) {
                            if (plain_odds == -1 || magic_odds == -1) {
                                if (plain_pick == seen_plain) {
                                    chosen = d;
                                }
                                ++seen_plain;
                            } else if ((defs[d][3] & 1) != 0) {
                                if (magic_pick == seen_magic) {
                                    chosen_magic = d;
                                }
                                ++seen_magic;
                            } else {
                                if (plain_pick == seen_plain) {
                                    chosen = d;
                                }
                                ++seen_plain;
                            }
                        }
                    }
                    if (magic && chosen_magic != -1) {
                        plain = false;
                        chosen = chosen_magic;
                    }
                    int slot = GameCanvas.free_instance_row(table);
                    if (slot == -1) {
                        continue;
                    }
                    if (n == 0 && forced != -1) {
                        chosen = forced;
                    }
                    table[slot][0] = GameCanvas.placement_exits[i][0];
                    table[slot][3] = flag;
                    if (category) {
                        apply_placement_category_def(chosen, plain, table[slot]);
                    } else {
                        int existing = -1;
                        for (int r = 0; r < table.length; ++r) {
                            if (table[r][4] == chosen && table[r][0] == table[slot][0]) {
                                existing = r;
                            }
                        }
                        if (existing >= 0) {
                            slot = existing;
                        } else {
                            table[slot][4] = chosen;
                            table[slot][5] = 0;
                            table[slot][count_col] = 0;
                        }
                    }
                    if (!category && chosen == 0 && count_col != -1) {
                        int unit = budget / 20;
                        int pack = (GameShell.random_below(unit) >> 2)
                                + GameShell.random_below(2)
                                + (GameShell.random_below(unit) >> 2)
                                + GameShell.random_below(2)
                                + (GameShell.random_below(unit) >> 2)
                                + GameShell.random_below(2);
                        int[] gold = table[slot];
                        byte col = count_col;
                        gold[col] = gold[col] + (unit >> 2) + 2 + pack;
                    } else if (count_col != -1) {
                        int[] stack = table[slot];
                        byte col = count_col;
                        stack[col] = stack[col] + GameShell.random_below(8) + 1;
                    }
                }
            }
        }
    }

    /** {@code a.b:(II)V} — {@code build_border_triggers}: the four edge triggers + the return blob. */
    public static void build_border_triggers(int back_x, int back_y) {
        GameCanvas.triggers = new int[4][7];
        GameCanvas.triggers[0] = new int[] {8, 1, 0, gen_w - 1, 0, 1, 0};
        GameCanvas.triggers[1] = new int[] {8, 1, 0, gen_w - 1, gen_h - 2, gen_h - 1, 0};
        GameCanvas.triggers[2] = new int[] {8, 1, 0, 1, 0, gen_h - 1, 0};
        GameCanvas.triggers[3] = new int[] {8, 1, gen_w - 2, gen_w - 1, 0, gen_h - 1, 0};
        GameCanvas.placement_blobs = new byte[1][5];
        GameCanvas.placement_blobs[0][0] = 41;
        GameCanvas.placement_blobs[0][1] = 0;
        GameCanvas.placement_blobs[0][2] = 0;
        GameCanvas.placement_blobs[0][3] = (byte) back_x;
        GameCanvas.placement_blobs[0][4] = (byte) back_y;
    }

    /** {@code a.a:(I)Z} — {@code map_exists}: preload the ≥53 d-pack template sections. */
    public static boolean map_exists(int want) {
        DataInputStream dis = null;
        boolean done = false;
        int loaded = 0;
        try {
            try {
                dis = new DataInputStream(
                        GameShell.instance.getClass().getResourceAsStream("d"));
                read_pack_header(dis);
                dis.readShort();
                short sections = dis.readShort();
                for (int i = 0; i < sections; ++i) {
                    short size = dis.readShort();
                    if (i >= 53) {
                        template_grids[loaded] = read_int_table(dis, false);
                        read_placement_tables(dis);
                        template_exits[loaded] = GameCanvas.placement_exits;
                        unload_world();
                        ++loaded;
                        LevelLoadTask.PROGRESS_PERCENT = 15 * loaded / want + 0;
                        if (loaded == want) {
                            done = true;
                            break;
                        }
                    } else {
                        dis.skip(size);
                    }
                }
                try {
                    dis.close();
                } catch (Exception ignored) {
                }
            } catch (Exception e) {
                e.printStackTrace();
                try {
                    dis.close();
                } catch (Exception ignored) {
                }
            }
            System.gc();
            return done;
        } catch (Throwable t) {
            try {
                dis.close();
            } catch (Exception ignored) {
            }
            throw t;
        }
    }

    /** {@code a.a:(II)Z} — {@code ensure_templates_and_alloc}: preload once, verify shapes, alloc. */
    public static boolean ensure_templates_and_alloc(int w, int h) {
        System.gc();
        int total = 0;
        for (int family = 0; family < template_counts.length; ++family) {
            for (int column = 0; column < template_counts[family].length; ++column) {
                total += template_counts[family][column];
            }
        }
        if (template_grids == null || template_exits == null) {
            template_grids = new int[total][][];
            template_exits = new int[total][][];
            if (!map_exists(total)) {
                template_grids = null;
                template_exits = null;
                return false;
            }
        }
        int base = 0;
        for (int family = 0; family < template_counts.length; ++family) {
            for (int column = 0; column < template_counts[family].length; ++column) {
                if (template_counts[family][column] != 0) {
                    if (template_grids[base] == null) {
                        return false;
                    }
                    int tw = template_grids[base][0].length;
                    int th = template_grids[base].length;
                    for (int i = 0; i < template_counts[family][column]; ++i) {
                        if (template_grids[base + i] == null) {
                            return false;
                        }
                        if (template_grids[base + i][0].length != tw
                                || template_grids[base + i].length != th) {
                            return false;
                        }
                    }
                    base += template_counts[family][column];
                }
            }
        }
        gen_cells = new byte[h][w];
        gen_cells_swap = new byte[h][w];
        gen_tiles = new int[h][w];
        gen_pick_scratch = new int[w * h];
        gen_cross_x = w >> 1;
        gen_cross_y = h >> 1;
        gen_north_x = w >> 1;
        gen_north_y = 0;
        gen_east_x = w - 1;
        gen_east_y = h >> 1;
        gen_south_x = w >> 1;
        gen_south_y = h - 1;
        gen_west_x = 0;
        gen_west_y = h >> 1;
        gen_exit_count = 0;
        gen_exit_rows = new int[100][11];
        gen_cap_cat0 = 0;
        gen_cap_cat1 = 0;
        gen_cap_objects = 0;
        gen_cap_cat2 = 0;
        return true;
    }

    /** {@code a.a:(III)Z} — {@code try_load_map}: the wilderness generation pipeline. */
    public static boolean try_load_map(int kind, int variant, int entry) {
        try {
            GameCanvas.save_game(3);
            System.currentTimeMillis();
            if (GameCanvas.player_state == null) {
                return false;
            }
            LevelLoadTask.PROGRESS_PERCENT = 0;
            int folded = kind;
            if (folded == 2) {
                folded = 0;
            }
            gen_terrain_kind = folded;
            short back_x = (short) (GameCanvas.player_state[0] & 0xFFFF);
            short back_y = (short) ((GameCanvas.player_state[0] & 0xFFFF0000) >> 16);
            unload_world();
            gen_w = 32;
            gen_h = 32;
            if (kind == 2) {
                GameCanvas.load_sprite_frame_default(7);
                level_origin_id = 458759;
            } else {
                GameCanvas.load_sprite_frame_default(0);
                GameCanvas.load_sprite_frame_default(3);
                level_origin_id = 196608;
            }
            tile_cell_width = GameCanvas.sprite_meta[(short) (level_origin_id & 0xFFFF) * 11 + 0]
                    / GameCanvas.sprite_meta[(short) (level_origin_id & 0xFFFF) * 11 + 5];
            tile_cell_height = GameCanvas.sprite_meta[(short) (level_origin_id & 0xFFFF) * 11 + 1]
                    / GameCanvas.sprite_meta[(short) (level_origin_id & 0xFFFF) * 11 + 6];
            if (!ensure_templates_and_alloc(gen_w, gen_h)) {
                return false;
            }
            LevelLoadTask.PROGRESS_PERCENT = 15;
            LevelLoadTask.PROGRESS_PERCENT = 15;
            System.currentTimeMillis();
            if (kind == 2) {
                GameCanvas.load_sprite_frame_default(7);
                level_origin_id = 458759;
            } else {
                GameCanvas.load_sprite_frame_default(0);
                GameCanvas.load_sprite_frame_default(3);
                level_origin_id = 196608;
            }
            carve_terrain(entry, folded, variant);
            System.currentTimeMillis();
            bake_tiles();
            LevelLoadTask.PROGRESS_PERCENT = 20;
            LevelLoadTask.PROGRESS_PERCENT = 20;
            stamp_border();
            System.currentTimeMillis();
            stamp_town(folded);
            stitch_templates();
            System.currentTimeMillis();
            pick_spawn(entry);
            System.currentTimeMillis();
            reopen_spawn_tiles();
            System.currentTimeMillis();
            tile_grid_width = gen_w;
            tile_grid_height = gen_h;
            GameCanvas.player_state[11] = -1;
            tile_map = gen_tiles;
            reset_world_nav_caches();
            GameCanvas.tile_render = new int[gen_h * 2 * gen_w * 2 * 3];
            GameCanvas.creature_aux = new int[GameCanvas.npc_entities.length][];
            GameCanvas.placement_category_0 = new int[gen_cap_cat0 + 15][9];
            GameCanvas.placement_category_1 = new int[gen_cap_cat1 + 15][9];
            GameCanvas.placement_objects = new int[gen_cap_objects + 15][7];
            GameCanvas.placement_items = new int[0][0];
            GameCanvas.placement_markers = new int[0][0];
            GameCanvas.placement_category_2 = new int[gen_cap_cat2 + 15][8];
            GameCanvas.clear_placement_table(GameCanvas.placement_category_0);
            GameCanvas.clear_placement_table(GameCanvas.placement_category_1);
            GameCanvas.clear_placement_table(GameCanvas.placement_objects);
            GameCanvas.clear_placement_table(GameCanvas.placement_category_2);
            stock_exits();
            System.currentTimeMillis();
            build_border_triggers(back_x, back_y);
            LevelLoadTask.PROGRESS_PERCENT = 25;
            build_level(gen_spawn_x, gen_spawn_y);
            System.currentTimeMillis();
            return true;
        } catch (Exception e) {
            e.printStackTrace();
            return false;
        }
    }

    /** {@code a.c:(III)V} — {@code load_map}: open + parse + build the map. */
    public static void load_map(int map, int x, int y) {
        if ((short) (GameCanvas.player_state[12] & 0xFFFF) <= 0) {
            return;
        }
        if (GameCanvas.player_state[11] != map) {
            if (map == 14) {
                GameCanvas.player_state[0] = 2031633;
            }
            GameCanvas.save_game(3);
        }
        reset_world_nav_caches();
        unload_world();
        LevelLoadTask.PROGRESS_PERCENT = 0;
        GameCanvas.player_state[11] = map;
        DataInputStream dis = null;
        try {
            dis = new DataInputStream(
                    GameShell.instance.getClass().getResourceAsStream("d"));
            read_pack_header(dis);
            tile_map = read_map_section(map, dis);
            try {
                dis.close();
            } catch (Exception ignored) {
            }
            System.gc();
            LevelLoadTask.PROGRESS_PERCENT = 25;
            GameCanvas.prefetch_dialogue_texts();
            build_level(x, y);
            GameCanvas.dispatch_trigger(2, 0, 0, 0, 0, true);
            GameCanvas.dispatch_trigger(18, x, y, 0, 0, false);
        } catch (Exception ignored) {
            try {
                dis.close();
            } catch (Exception ignored_close) {
            }
        } catch (Throwable thrown) {
            try {
                dis.close();
            } catch (Exception ignored_close) {
            }
            throw thrown;
        }
    }

    /** {@code a.a:[[I} — the entity spatial grid: per-tile linked-list heads into {@code entities}. */
    public static int[][] entity_spatial_grid;

    /** {@code a.o:[I} — {@code scratch_o}: the shared pre-move bounding-box scratch. */
    public static int[] scratch_o = new int[4];

    /**
     * {@code a.p:[I} — {@code scratch_p}: the shared post-move box scratch —
     * {@code axis_move} reads its STALE previous content for {@code scratch_h}
     * before recomputing it (the recorded retail quirk).
     */
    public static int[] scratch_p = new int[4];

    /** {@code a.h:[I} — {@code scratch_h}: the leading-side comparison center. */
    public static int[] scratch_h = new int[2];

    /** {@code a.b:[I} — {@code scratch_b}: the per-neighbour bbox-center scratch. */
    public static int[] scratch_b = new int[2];

    /** {@code a.s:[I} — {@code scratch_s}: the single-axis sweep box. */
    public static int[] scratch_s = new int[4];

    /** {@code a.x:[I} — {@code scratch_x}: the sweep-box center. */
    public static int[] scratch_x = new int[2];

    /** {@code a.d:[I} (1-D) — {@code scratch_d}: the blocking-neighbour center scratch. */
    public static int[] scratch_d = new int[2];

    /** {@code a.e:[I} — the half-tile occupancy-cell bounding-box scratch. */
    public static int[] scratch_e = new int[4];

    /** {@code a.t:[I} — {@code scratch_t}: a shared geometry scratch (D6 locals in Rust). */
    public static int[] scratch_t = new int[2];

    /** {@code a.v:[I} — {@code scratch_v}. */
    public static int[] scratch_v = new int[4];

    /** {@code a.u:[I} — {@code scratch_u}. */
    public static int[] scratch_u = new int[2];

    /** {@code a.q:[I} — {@code scratch_q}. */
    public static int[] scratch_q = new int[2];

    /** {@code a.k:[I} — {@code scratch_k}. */
    public static int[] scratch_k = new int[4];

    /** {@code a.a:[I} — {@code scratch_a}. */
    public static int[] scratch_a = new int[4];

    /** {@code a.f:[I} — {@code scratch_f}. */
    public static int[] scratch_f = new int[4];

    /** {@code a.g:[I} — {@code scratch_g}. */
    public static int[] scratch_g = new int[2];

    /** {@code a.l:[I} — {@code scratch_l}. */
    public static int[] scratch_l = new int[4];

    /** {@code a.n:[I} — {@code scratch_n}. */
    public static int[] scratch_n = new int[2];

    /** {@code a.r:[I} (1-D) — {@code scratch_r}. */
    public static int[] scratch_r = new int[4];

    /** {@code a.c:[I} (1-D) — {@code scratch_c}. */
    public static int[] scratch_c = new int[2];

    /** {@code a.c:[[[I} — {@code model_page_cache}: the six-class model page cache. */
    private static int[][][] model_page_cache = new int[6][][];

    /**
     * {@code a.c:[[I} — {@code template_counts}: per terrain family, the d-pack
     * >= 53 template-section counts the generator preload/stitcher walk (nee
     * template_counts, G-31 — nothing model-page-related reads it; the double
     * sum sizes the TEMPLATE preload).
     */
    public static int[][] template_counts = {
        {0, 0},
        {0, 0},
        {11, 15, 8},
        {0, 0},
        {0, 0},
        {0, 0},
        {0, 2},
        {0, 0},
        {10, 9, 13},
        {0, 0},
        {1, 6, 5, 6},
        {0, 0},
        {0, 0},
        {0, 5},
    };

    /**
     * {@code a.a:[B} — {@code autotile_variants}: the 6-stride autotile table keyed
     * by tile class — four variant bytes, the neighbor-map row (offset 4), and the
     * corner flag (offset 5).
     */
    public static byte[] autotile_variants = {
        -1, -1, -1, -1, 0, 0, -1, -1, -1, -1, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 0, 0, 3, 0, 23, 23,
        24, 1, 1, 0, 9, 10, 11, 23, 2, 0, 2, 2, 2, 2, 3, 0, 2, 2, 2, 2, 3, 0, 17, 15, 16, 2, 0,
        1, 12, 12, 12, 12, 0, 1, 4, 2, 3, 0, 0, 1, 1, 1, 1, 1, 0, 1, 33, 31, 32, 33, 0, 1, 6, 6,
        6, 6, 0, 1
    };

    /**
     * {@code a.c:[[B} — {@code autotile_neighbor_map}: per autotile class a row of
     * 16 neighbor-mask pairs (variant offset, source column).
     */
    public static byte[][] autotile_neighbor_map = {
        {0, 3, 0, 3, 0, 3, 1, 2, 0, 3, 0, 3, 3, 2, 5, 1, 0, 3, 0, 2, 0, 3, 0, 1, 2, 2, 6, 1, 2, 1, 0, 0},
        {0, 3, 0, 3, 0, 3, 1, 2, 0, 3, 0, 3, 3, 2, 0, 0, 0, 3, 0, 2, 0, 3, 0, 0, 2, 2, 0, 0, 0, 0, 0, 0},
        {0, 3, 0, 1, 0, 3, 0, 1, 2, 1, 0, 0, 2, 1, 0, 0, 0, 3, 0, 1, 0, 3, 0, 1, 2, 1, 0, 0, 2, 1, 0, 0},
        {0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0}
    };

    /**
     * {@code a.b:[B} — {@code autotile_corner_map}: the mask-15 corner-pick table
     * ({@code autotile_corner_map[mask ^ 15]}).
     */
    public static byte[] autotile_corner_map = {0, 3, 1, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0};

    /**
     * {@code a.a:([I[I)V} — {@code entity_project}: an entity's render point
     * {@code [x, y, z]}: the reference point plus the elevation; only 0x1000
     * (creature/exit-class) rows rise, by {@code col6 * 4096}.
     */
    public static void entity_project(int[] entity, int[] out) {
        entity_point(entity, out);
        out[2] = 0;
        if ((entity[3] & 0x1000) != 0) {
            out[2] = entity[6] * 4096;
        }
    }

    /**
     * {@code a.b:([I[I)Z} — {@code has_clear_shot}: the ranged-attack clear-shot gate —
     * reference-point both entities, raycast between them (los mask 4144), and accept a
     * fully clear line or one whose first blocker is the target itself. NOT YET RECOVERED.
     */
    public static boolean has_clear_shot(int[] attacker, int[] target) {
        entity_point(attacker, scratch_n);
        entity_point(target, scratch_g);
        int hit = los_clear(scratch_n[0], scratch_n[1], scratch_g[0], scratch_g[1], 4144, scratch_c, true);
        return hit == -2 || hit == (short) (target[2] & 0xFFFF);
    }

    /** {@code a.a:(IIII)V} — {@code write_node_parent}: pack the parent tile into {@code S[+2]} bits 0-13. */
    public static void write_node_parent(int x, int y, int px, int py) {
        int packed = px & 0x7F | (py & 0x7F) << 7;
        int base = y * tile_grid_width * 2 * 3 + x * 3;
        int c1 = base + 2;
        GameCanvas.tile_render[c1] = GameCanvas.tile_render[c1] & 0xFFFFC000;
        int c2 = base + 2;
        GameCanvas.tile_render[c2] = GameCanvas.tile_render[c2] | packed & 0x3FFF;
    }

    /** {@code a.b:(II)I} — {@code node_parent}: decode the parent tile packed in {@code S[+2]} bits 0-13. */
    public static int node_parent(int x, int y) {
        int v = GameCanvas.tile_render[y * tile_grid_width * 2 * 3 + x * 3 + 2];
        int px = v & 0x7F;
        int py = v >> 7 & 0x7F;
        return (short) px & 0xFFFF | (short) py << 16 & 0xFFFF0000;
    }

    /**
     * {@code a.a:(IIII[I[I)Z} — {@code segment_clip}: clip the segment
     * {@code (x0,y0)-(x1,y1)} against the box {@code [x0,y0,x1,y1]}, writing the
     * entry/clear point into {@code out}; true when the segment crosses a near
     * edge (each interpolation widens to long before the multiply).
     */
    public static boolean segment_clip(int x0, int y0, int x1, int y1, int[] box, int[] out) {
        int step_x = 0;
        int step_y = 0;
        boolean crossed_x = false;
        boolean crossed_y = false;
        boolean clipped = false;
        int dx = x1 - x0;
        if (dx < 0 && box[2] <= x0 && box[2] >= x1) {
            step_x = box[2] - x0;
            crossed_x = true;
        }
        if (dx > 0 && box[0] >= x0 && box[0] <= x1) {
            step_x = box[0] - x0;
            crossed_x = true;
        }
        if (crossed_x) {
            int cy = y0 + (int) ((long) (y1 - y0) * (long) step_x / (long) (x1 - x0));
            if (cy >= box[1] && cy <= box[3]) {
                x1 = x0 + step_x;
                y1 = cy;
                clipped = true;
            }
        }
        int dy = y1 - y0;
        if (dy < 0 && box[3] <= y0 && box[3] >= y1) {
            step_y = box[3] - y0;
            crossed_y = true;
        }
        if (dy > 0 && box[1] >= y0 && box[1] <= y1) {
            step_y = box[1] - y0;
            crossed_y = true;
        }
        if (crossed_y) {
            int cx = x0 + (int) ((long) (x1 - x0) * (long) step_y / (long) (y1 - y0));
            if (cx >= box[0] && cx <= box[2]) {
                x1 = cx;
                y1 = y0 + step_y;
                clipped = true;
            }
        }
        out[0] = x1;
        out[1] = y1;
        return clipped;
    }

    /** {@code a.a:(IIIII[I)I} — {@code los_clear_default}: the non-scanning raycast forwarder. */
    public static int los_clear_default(int x0, int y0, int x1, int y1, int mask, int[] out) {
        return los_clear(x0, y0, x1, y1, mask, out, false);
    }

    /**
     * {@code a.a:(IIIII[IZ)I} — {@code los_clear}: the path-clearance raycast from
     * {@code (x0, y0)} to {@code (x1, y1)}: -2 clear, -1 tile-walled, else the blocking
     * entity index; {@code out} takes the hit point.
     */
    public static int los_clear(int x0, int y0, int x1, int y1, int mask, int[] out, boolean scan) {
        boolean hit_wall = false;
        boolean hit_entity = false;
        int hit = -2;
        if (y1 - y0 > 0) {
            int y_cursor = y0;
            int y_step = 4096 - (y0 % 4096);
            while (true) {
                int y = y_cursor + y_step;
                if (y >= y1) {
                    break;
                }
                int x = x0 + (int) ((long) (x1 - x0) * (long) (y - y0) / (long) (y1 - y0));
                if (!GameCanvas.tile_walkable(x >> 12, y >> 12)) {
                    x1 = x;
                    y1 = y;
                    hit_wall = true;
                    break;
                }
                y_cursor = y;
                y_step = 4096;
            }
        }
        if (y1 - y0 < 0) {
            int y_cursor = y0 - (y0 % 4096);
            int y_step = 1;
            while (true) {
                int y = y_cursor - y_step;
                if (y <= y1) {
                    break;
                }
                int x = x0 + (int) ((long) (x1 - x0) * (long) (y - y0) / (long) (y1 - y0));
                if (!GameCanvas.tile_walkable(x >> 12, y >> 12)) {
                    x1 = x;
                    y1 = y;
                    hit_wall = true;
                    break;
                }
                y_cursor = y;
                y_step = 4096;
            }
        }
        if (x1 - x0 > 0) {
            int x_cursor = x0;
            int x_step = 4096 - (x0 % 4096);
            while (true) {
                int x = x_cursor + x_step;
                if (x >= x1) {
                    break;
                }
                int y = y0 + (int) ((long) (y1 - y0) * (long) (x - x0) / (long) (x1 - x0));
                if (!GameCanvas.tile_walkable(x >> 12, y >> 12)) {
                    x1 = x;
                    y1 = y;
                    hit_wall = true;
                    break;
                }
                x_cursor = x;
                x_step = 4096;
            }
        }
        if (x1 - x0 < 0) {
            int x_cursor = x0 - (x0 % 4096);
            int x_step = 1;
            while (true) {
                int x = x_cursor - x_step;
                if (x <= x1) {
                    break;
                }
                int y = y0 + (int) ((long) (y1 - y0) * (long) (x - x0) / (long) (x1 - x0));
                if (!GameCanvas.tile_walkable(x >> 12, y >> 12)) {
                    x1 = x;
                    y1 = y;
                    hit_wall = true;
                    break;
                }
                x_cursor = x;
                x_step = 4096;
            }
        }
        if (x0 < x1) {
            scratch_f[0] = x0;
            scratch_f[2] = x1;
        } else {
            scratch_f[0] = x1;
            scratch_f[2] = x0;
        }
        if (y0 < y1) {
            scratch_f[1] = y0;
            scratch_f[3] = y1;
        } else {
            scratch_f[1] = y1;
            scratch_f[3] = y0;
        }
        int entity = scan_entities(scratch_f, mask);
        out[0] = x1;
        out[1] = y1;
        while (entity != -1) {
            if ((entities[entity][3] & 32768) != 0) {
                entity = (short) ((entities[entity][1] & 0xFFFF0000) >> 16);
            } else if (!scan
                    || (entities[entity][3] & 4096) == 0
                    || GameCanvas.def_w[entities[entity][4]][5] == 0) {
                entity_bbox(entities[entity], scratch_f);
                if (segment_clip(x0, y0, out[0], out[1], scratch_f, out)) {
                    hit_entity = true;
                    hit = entity;
                }
                entity = (short) ((entities[entity][1] & 0xFFFF0000) >> 16);
            } else {
                entity = (short) ((entities[entity][1] & 0xFFFF0000) >> 16);
            }
        }
        if (!hit_wall && !hit_entity) {
            return -2;
        }
        if (hit_wall) {
            return -1;
        }
        return hit;
    }

    /**
     * {@code a.c:([I)I} — {@code entity_depth_key}: the world z-sort key — 0x1000
     * rows use their reference-point y plus the descriptor depth bias (col 4);
     * everything else the bounding-box bottom edge. Smaller = farther back.
     */
    public static int entity_depth_key(int[] entity) {
        if ((entity[3] & 0x1000) != 0) {
            entity_point(entity, scratch_t);
            return scratch_t[1] + GameCanvas.entity_descriptor(entity)[4];
        }
        entity_bbox(entity, scratch_v);
        return scratch_v[3];
    }

    /** {@code a.f:()V} — {@code alloc_entity_spatial_grid}: every cell -1 (empty head). */
    public static void alloc_entity_spatial_grid() {
        entity_spatial_grid = new int[tile_grid_height][tile_grid_width];
        for (int i = 0; i < entity_spatial_grid.length; ++i) {
            for (int j = 0; j < entity_spatial_grid[i].length; ++j) {
                entity_spatial_grid[i][j] = -1;
            }
        }
    }

    /** {@code a.i:()V} — {@code free_entity_spatial_grid}: {@code entity_spatial_grid = null}. */
    public static void free_entity_spatial_grid() {
        entity_spatial_grid = null;
    }

    /** {@code a.e:()V} — {@code free_entity_table}: {@code entities = null}. */
    public static void free_entity_table() {
        entities = null;
    }

    /**
     * {@code a.o:(Ljava/io/DataInputStream;)V} — {@code read_pack_header}: consume the
     * nine {@code d}-pack header sections in their retail order.
     */
    public static void read_pack_header(DataInputStream dis) throws IOException {
        read_entity_defs(dis);
        read_def_r(dis);
        read_def_c(dis);
        read_def_e(dis);
        read_def_p(dis);
        read_sprite_defs(dis);
        read_def_h(dis);
        read_def_u(dis);
        read_def_g(dis);
    }

    /**
     * {@code a.b:(Ljava/io/DataInputStream;)V} — {@code read_placement_tables}: decode
     * the ten per-map placement tables after the tile table, in the retail order.
     */
    public static void read_placement_tables(DataInputStream dis) throws IOException {
        read_placement_creatures(dis);
        read_placement_objects(dis);
        read_placement_items(dis);
        read_placement_category(dis, 0);
        read_placement_category(dis, 1);
        read_placement_exits(dis);
        read_placement_category(dis, 2);
        read_placement_markers(dis);
        read_placement_triggers(dis);
        read_placement_blobs(dis);
    }

    /**
     * {@code a.a:(ILjava/io/DataInputStream;)[[I} — {@code read_map_section}: derive the
     * map category, reset the placement tallies, read the map directory (allocating the
     * per-level bitmask tables once), then skip section by section to map {@code n},
     * read its tile table, and decode its placement body.
     */
    public static int[][] read_map_section(int n, DataInputStream dis) throws IOException {
        map_category = 0;
        if (n == 4 || n == 15) {
            map_category = 1;
        }
        if (n == 5 || n == 16) {
            map_category = 0;
        }
        if (n == 6 || n == 17) {
            map_category = 2;
        }
        if (n == 7 || n == 18) {
            map_category = 3;
        }
        if (n == 12 || n == 48) {
            map_category = 4;
        }
        if (n == 3 || n == 24) {
            map_category = 0;
        }
        tally_b = 0;
        tally_j = 0;
        tally_l = 0;
        tally_k = 0;
        tally_n = 0;
        tally_e = 0;
        tally_c = 0;
        dis.readShort();
        int maps = dis.readShort();
        if (GameCanvas.level_bitmask_n == null) {
            GameCanvas.level_bitmask_n = new int[maps];
            GameCanvas.level_bitmask_o = new int[maps];
            GameCanvas.enemies_killed_mask = new int[maps];
            GameCanvas.level_bitmask_k = new int[maps];
            GameCanvas.level_bitmask_t = new int[maps];
            GameCanvas.level_bitmask_m = new int[maps];
            GameCanvas.level_bitmask_j = new int[maps];
            GameCanvas.level_bitmask_p = new int[maps];
        }
        for (int i = 0; i < maps; ++i) {
            short len = dis.readShort();
            if (i == n) {
                int[][] grid = read_int_table(dis, true);
                read_placement_tables(dis);
                return grid;
            }
            dis.skip(len);
        }
        return null;
    }

    /**
     * {@code a.a:(Ljava/io/DataInputStream;Z)[[I} — {@code read_int_table}: read the
     * grid dimensions then fold each of the {@code planes} packed 16-bit planes into
     * the one int grid via {@code read_packed_int_table}.
     */
    public static int[][] read_int_table(DataInputStream dis, boolean stamp_origin)
            throws IOException {
        tile_grid_width = dis.readShort();
        tile_grid_height = dis.readShort();
        int planes = dis.readByte();
        int[][] grid = null;
        for (int i = 0; i < planes; ++i) {
            grid = read_packed_int_table(dis, i, grid, stamp_origin);
        }
        return grid;
    }

    /**
     * {@code a.a:(Ljava/io/DataInputStream;I[[IZ)[[I} — {@code read_packed_int_table}:
     * one 16-bit plane of the tile grid — the raw (encoding 0) or RLE (encoding 1)
     * cells OR-folded into the plane's half of each int; the header also sets the tile
     * cell size (8 on map 0, else 16) and, with {@code stamp_origin}, the level-origin
     * half. An unknown encoding is an {@code IOException}.
     */
    public static int[][] read_packed_int_table(
            DataInputStream dis, int plane, int[][] grid, boolean stamp_origin) throws IOException {
        int w = dis.readShort();
        int h = dis.readShort();
        byte origin = dis.readByte();
        if (GameCanvas.player_state[11] == 0) {
            tile_cell_width = 8;
            tile_cell_height = 8;
        } else {
            tile_cell_width = 16;
            tile_cell_height = 16;
        }
        if (stamp_origin) {
            if (plane == 0) {
                level_origin_id &= 0xFFFF0000;
                level_origin_id |= (short) origin & 0xFFFF;
            } else {
                level_origin_id &= 0xFFFF;
                level_origin_id |= (short) origin << 16 & 0xFFFF0000;
            }
        }
        byte encoding = dis.readByte();
        switch (encoding) {
            case 0: {
                if (grid == null) {
                    grid = new int[h][w];
                }
                for (int i = 0; i < h; ++i) {
                    int col = 0;
                    while (col < w) {
                        byte lo = dis.readByte();
                        byte hi = dis.readByte();
                        int v = (lo | hi << 8) << 16 * plane;
                        int[] row = grid[i];
                        int at = col++;
                        row[at] = row[at] | v & 65535 << 16 * plane;
                    }
                }
                break;
            }
            case 1: {
                if (grid == null) {
                    grid = new int[h][w];
                }
                int col = 0;
                int rowAt = 0;
                while (rowAt < h) {
                    int v;
                    int run = dis.readByte();
                    if (run < 0) {
                        while (++run <= 0) {
                            v = -1 << 16 * plane;
                            int[] row = grid[rowAt];
                            int at = col++;
                            row[at] = row[at] | v & 65535 << 16 * plane;
                            if (col < w) {
                                continue;
                            }
                            col = 0;
                            ++rowAt;
                        }
                        continue;
                    }
                    while (--run >= 0) {
                        v = dis.readByte();
                        byte hi = dis.readByte();
                        int packed = (v | hi << 8) << 16 * plane;
                        int[] row = grid[rowAt];
                        int at = col++;
                        row[at] = row[at] | packed & 65535 << 16 * plane;
                        if (col < w) {
                            continue;
                        }
                        col = 0;
                        ++rowAt;
                    }
                }
                break;
            }
            default: {
                throw new IOException();
            }
        }
        return grid;
    }

    /**
     * {@code a.i:(Ljava/io/DataInputStream;)V} — {@code read_entity_defs}: the
     * 30-column creature def table {@code npc_defs} (once; a re-read skips the
     * section) — the packed id, the stat/slot bytes, the derived speed
     * (4096 / step) and base reach (byte * 4096 / 10), the type-bit + flag byte
     * into col 13, the tile-scaled bbox corners (cols 2/3), the faction/name
     * pack (col 1), the optional col-4 sub-bytes, and the type-9 col-4 clamp.
     */
    public static void read_entity_defs(DataInputStream dis) throws IOException {
        short len = dis.readShort();
        int n = dis.readShort();
        if (GameCanvas.npc_defs == null) {
            GameCanvas.npc_defs = new int[n][30];
            for (int i = 0; i < n; ++i) {
                GameCanvas.npc_defs[i][13] = 0;
                GameCanvas.npc_defs[i][0] = dis.readByte() << 16 | dis.readShort();
                GameCanvas.npc_defs[i][6] = dis.readShort();
                GameCanvas.npc_defs[i][12] = dis.readShort();
                GameCanvas.npc_defs[i][5] = dis.readByte();
                GameCanvas.npc_defs[i][7] = dis.readByte();
                GameCanvas.npc_defs[i][8] = dis.readByte();
                GameCanvas.npc_defs[i][10] = dis.readByte();
                GameCanvas.npc_defs[i][17] = dis.readByte();
                GameCanvas.npc_defs[i][18] = dis.readByte();
                GameCanvas.npc_defs[i][19] = dis.readByte();
                GameCanvas.npc_defs[i][20] = dis.readByte();
                GameCanvas.npc_defs[i][11] = dis.readByte();
                GameCanvas.npc_defs[i][14] = dis.readByte();
                GameCanvas.npc_defs[i][15] = dis.readByte();
                GameCanvas.npc_defs[i][16] = dis.readByte();
                GameCanvas.npc_defs[i][25] = dis.readByte();
                GameCanvas.npc_defs[i][27] = dis.readByte();
                GameCanvas.npc_defs[i][23] = dis.readByte();
                GameCanvas.npc_defs[i][24] = dis.readByte();
                GameCanvas.npc_defs[i][26] = dis.readByte();
                GameCanvas.npc_defs[i][21] = dis.readByte();
                GameCanvas.npc_defs[i][22] = dis.readByte();
                GameCanvas.npc_defs[i][28] = dis.readByte();
                GameCanvas.npc_defs[i][9] = 4096 / dis.readByte();
                GameCanvas.npc_defs[i][29] = dis.readByte() * 4096 / 10;
                int[] row = GameCanvas.npc_defs[i];
                row[13] = row[13] | 1 << dis.readByte();
                byte flags = dis.readByte();
                if ((flags & 1) != 0) {
                    int[] row2 = GameCanvas.npc_defs[i];
                    row2[13] = row2[13] | 0x200;
                }
                if ((flags & 2) != 0) {
                    int[] row2 = GameCanvas.npc_defs[i];
                    row2[13] = row2[13] | 0x400;
                }
                if ((flags & 4) != 0) {
                    int[] row2 = GameCanvas.npc_defs[i];
                    row2[13] = row2[13] | 0x800;
                }
                if ((flags & 8) != 0) {
                    int[] row2 = GameCanvas.npc_defs[i];
                    row2[13] = row2[13] | 0x80;
                }
                int box = dis.readInt();
                GameCanvas.npc_defs[i][2] =
                        (short) (((byte) (box >> 24 & 0xFF) << 12) / tile_cell_width) & 0xFFFF
                                | (short) (((byte) (box >> 8 & 0xFF) << 12) / tile_cell_width) << 16
                                        & 0xFFFF0000;
                GameCanvas.npc_defs[i][3] =
                        (short) (((byte) (box >> 16 & 0xFF) << 12) / tile_cell_width) & 0xFFFF
                                | (short) (((byte) (box & 0xFF) << 12) / tile_cell_width) << 16
                                        & 0xFFFF0000;
                GameCanvas.npc_defs[i][1] =
                        dis.readShort() & 0xFFFF | (short) dis.readByte() << 16 & 0xFFFF0000;
                GameCanvas.npc_defs[i][4] = -1;
                byte sub = dis.readByte();
                if (sub == 1) {
                    int[] row2 = GameCanvas.npc_defs[i];
                    row2[4] = row2[4] & 0xFFFFFF00;
                    int[] row3 = GameCanvas.npc_defs[i];
                    row3[4] = row3[4] | dis.readByte() & 0xFF;
                    int[] row4 = GameCanvas.npc_defs[i];
                    row4[4] = row4[4] & 0xFFFF00FF;
                    int[] row5 = GameCanvas.npc_defs[i];
                    row5[4] = row5[4] | dis.readByte() << 8 & 0xFF00;
                    int[] row6 = GameCanvas.npc_defs[i];
                    row6[4] = row6[4] & 0xFF00FFFF;
                    int[] row7 = GameCanvas.npc_defs[i];
                    row7[4] = row7[4] | dis.readByte() << 16 & 0xFF0000;
                }
                if (GameCanvas.npc_defs[i][27] != 9) {
                    continue;
                }
                int[] row2 = GameCanvas.npc_defs[i];
                row2[4] = row2[4] & 0xFFFFFF00;
                int[] row3 = GameCanvas.npc_defs[i];
                row3[4] = row3[4] | 0;
                int[] row4 = GameCanvas.npc_defs[i];
                row4[4] = row4[4] & 0xFFFF00FF;
                int[] row5 = GameCanvas.npc_defs[i];
                row5[4] = row5[4] | 0;
                int[] row6 = GameCanvas.npc_defs[i];
                row6[4] = row6[4] & 0xFF00FFFF;
                int[] row7 = GameCanvas.npc_defs[i];
                row7[4] = row7[4] | 0;
                int[] row8 = GameCanvas.npc_defs[i];
                row8[4] = row8[4] & 0xFFFF;
                int[] row9 = GameCanvas.npc_defs[i];
                row9[4] = row9[4] | 0;
            }
        } else {
            dis.skip(len - 2);
        }
    }

    /** {@code a.q:(Ljava/io/DataInputStream;)V} — {@code read_def_r}: the 7-column {@code def_r} table (once). */
    public static void read_def_r(DataInputStream dis) throws IOException {
        short len = dis.readShort();
        int n = dis.readShort();
        if (GameCanvas.def_r == null) {
            GameCanvas.def_r = new int[n][7];
            for (int i = 0; i < n; ++i) {
                GameCanvas.def_r[i][0] = dis.readByte() << 16 | dis.readShort();
                GameCanvas.def_r[i][5] = dis.readByte();
                GameCanvas.def_r[i][3] = dis.readByte();
                GameCanvas.def_r[i][6] = dis.readByte();
                GameCanvas.def_r[i][4] = dis.readShort();
                int[] row = GameCanvas.def_r[i];
                row[1] = row[1] & 0xFFFF0000;
                int[] row2 = GameCanvas.def_r[i];
                row2[1] = row2[1] | dis.readShort() & 0xFFFF;
                GameCanvas.def_r[i][2] = dis.readByte();
            }
        } else {
            dis.skip(len - 2);
        }
    }

    /** {@code a.d:(Ljava/io/DataInputStream;)V} — {@code read_def_c}: the 5-column {@code def_c} table (once). */
    public static void read_def_c(DataInputStream dis) throws IOException {
        short len = dis.readShort();
        int n = dis.readShort();
        if (GameCanvas.def_c == null) {
            GameCanvas.def_c = new int[n][5];
            for (int i = 0; i < n; ++i) {
                GameCanvas.def_c[i][0] = dis.readByte() << 16 | dis.readShort();
                GameCanvas.def_c[i][3] = dis.readByte() << 16 | dis.readShort();
                GameCanvas.def_c[i][4] = dis.readByte();
                int[] row = GameCanvas.def_c[i];
                row[1] = row[1] & 0xFFFF0000;
                int[] row2 = GameCanvas.def_c[i];
                row2[1] = row2[1] | dis.readShort() & 0xFFFF;
                GameCanvas.def_c[i][2] = dis.readByte();
            }
        } else {
            dis.skip(len - 2);
        }
    }

    /**
     * {@code a.c:(Ljava/io/DataInputStream;)V} — {@code read_def_e}: the 17-column
     * {@code def_e} item/weapon table (once) — class, damage, packed col 10, the
     * range (byte * 4096 / 10), speed, the sprite id, crit, the -1-seeded
     * variable affix list (cols 5..9, its presence setting col-3 bit 1), the
     * name pack, and cols 2/16.
     */
    public static void read_def_e(DataInputStream dis) throws IOException {
        short len = dis.readShort();
        int n = dis.readShort();
        if (GameCanvas.def_e == null) {
            GameCanvas.def_e = new int[n][17];
            for (int i = 0; i < n; ++i) {
                GameCanvas.def_e[i][0] = dis.readByte() << 16 | dis.readShort();
                GameCanvas.def_e[i][15] = dis.readByte();
                GameCanvas.def_e[i][11] = dis.readByte();
                GameCanvas.def_e[i][10] =
                        (short) dis.readByte() & 0xFFFF | (short) dis.readByte() << 16 & 0xFFFF0000;
                GameCanvas.def_e[i][13] = dis.readByte() * 4096 / 10;
                GameCanvas.def_e[i][12] = dis.readByte();
                GameCanvas.def_e[i][4] = dis.readShort();
                GameCanvas.def_e[i][14] = dis.readByte();
                for (int k = 0; k < 5; ++k) {
                    GameCanvas.def_e[i][5 + k] = -1;
                }
                byte affixes = dis.readByte();
                if (affixes >= 1) {
                    int[] row = GameCanvas.def_e[i];
                    row[3] = row[3] | 1;
                    for (int j = 0; j < affixes; ++j) {
                        GameCanvas.def_e[i][5 + j] =
                                (short) dis.readByte() & 0xFFFF
                                        | (short) dis.readByte() << 16 & 0xFFFF0000;
                    }
                }
                int[] row = GameCanvas.def_e[i];
                row[1] = row[1] & 0xFFFF0000;
                int[] row2 = GameCanvas.def_e[i];
                row2[1] = row2[1] | dis.readShort() & 0xFFFF;
                GameCanvas.def_e[i][2] = dis.readByte();
                GameCanvas.def_e[i][16] = dis.readByte();
            }
        } else {
            dis.skip(len - 2);
        }
    }

    /**
     * {@code a.l:(Ljava/io/DataInputStream;)V} — {@code read_def_p}: the 14-column
     * {@code def_p} table (once), with the same -1-seeded affix list as def_e.
     */
    public static void read_def_p(DataInputStream dis) throws IOException {
        short len = dis.readShort();
        int n = dis.readShort();
        if (GameCanvas.def_p == null) {
            GameCanvas.def_p = new int[n][14];
            for (int i = 0; i < n; ++i) {
                GameCanvas.def_p[i][0] = dis.readByte() << 16 | dis.readShort();
                GameCanvas.def_p[i][10] =
                        (short) dis.readByte() & 0xFFFF | (short) dis.readByte() << 16 & 0xFFFF0000;
                GameCanvas.def_p[i][11] = dis.readByte();
                GameCanvas.def_p[i][12] = dis.readByte();
                GameCanvas.def_p[i][13] = dis.readByte();
                GameCanvas.def_p[i][4] = dis.readShort();
                for (int k = 0; k < 5; ++k) {
                    GameCanvas.def_p[i][5 + k] = -1;
                }
                byte affixes = dis.readByte();
                if (affixes >= 1) {
                    int[] row = GameCanvas.def_p[i];
                    row[3] = row[3] | 1;
                    for (int j = 0; j < affixes; ++j) {
                        GameCanvas.def_p[i][5 + j] =
                                (short) dis.readByte() & 0xFFFF
                                        | (short) dis.readByte() << 16 & 0xFFFF0000;
                    }
                }
                int[] row = GameCanvas.def_p[i];
                row[1] = row[1] & 0xFFFF0000;
                int[] row2 = GameCanvas.def_p[i];
                row2[1] = row2[1] | dis.readShort() & 0xFFFF;
                GameCanvas.def_p[i][2] = dis.readByte();
            }
        } else {
            dis.skip(len - 2);
        }
    }

    /**
     * {@code a.p:(Ljava/io/DataInputStream;)V} — {@code read_sprite_defs}: the
     * 6-column {@code def_w} sprite/tile-graphic table (once) — the tile-scaled
     * corner packs (cols 2/3), the scaled col 4, and the col-1 pack whose high
     * byte's sign bit sets col 5.
     */
    public static void read_sprite_defs(DataInputStream dis) throws IOException {
        short len = dis.readShort();
        int n = dis.readShort();
        if (GameCanvas.def_w == null) {
            GameCanvas.def_w = new int[n][6];
            for (int i = 0; i < n; ++i) {
                int box = dis.readInt();
                GameCanvas.def_w[i][2] =
                        (short) (((byte) (box >> 24 & 0xFF) << 12) / tile_cell_width) & 0xFFFF
                                | (short) (((byte) (box >> 8 & 0xFF) << 12) / tile_cell_width) << 16
                                        & 0xFFFF0000;
                GameCanvas.def_w[i][3] =
                        (short) (((byte) (box >> 16 & 0xFF) << 12) / tile_cell_width) & 0xFFFF
                                | (short) (((byte) (box & 0xFF) << 12) / tile_cell_width) << 16
                                        & 0xFFFF0000;
                GameCanvas.def_w[i][4] = (dis.readByte() << 12) / tile_cell_width;
                short name = dis.readShort();
                int high = dis.readByte();
                if ((high & 0x80) == 128) {
                    GameCanvas.def_w[i][5] = 1;
                    high = (byte) (high & 0x7F);
                }
                GameCanvas.def_w[i][1] =
                        (short) name & 0xFFFF | (short) high << 16 & 0xFFFF0000;
            }
        } else {
            dis.skip(len - 2);
        }
    }

    /**
     * {@code a.r:(Ljava/io/DataInputStream;)V} — {@code read_def_h}: the 12-column
     * {@code def_h} table (once), with the -1-seeded affix list.
     */
    public static void read_def_h(DataInputStream dis) throws IOException {
        short len = dis.readShort();
        int n = dis.readShort();
        if (GameCanvas.def_h == null) {
            GameCanvas.def_h = new int[n][12];
            for (int i = 0; i < n; ++i) {
                GameCanvas.def_h[i][0] = dis.readByte() << 16 | dis.readShort();
                GameCanvas.def_h[i][10] = dis.readByte();
                GameCanvas.def_h[i][11] = dis.readByte();
                GameCanvas.def_h[i][4] = dis.readShort();
                for (int k = 0; k < 5; ++k) {
                    GameCanvas.def_h[i][5 + k] = -1;
                }
                byte affixes = dis.readByte();
                if (affixes >= 1) {
                    int[] row = GameCanvas.def_h[i];
                    row[3] = row[3] | 1;
                    for (int j = 0; j < affixes; ++j) {
                        GameCanvas.def_h[i][5 + j] =
                                (short) dis.readByte() & 0xFFFF
                                        | (short) dis.readByte() << 16 & 0xFFFF0000;
                    }
                }
                int[] row = GameCanvas.def_h[i];
                row[1] = row[1] & 0xFFFF0000;
                int[] row2 = GameCanvas.def_h[i];
                row2[1] = row2[1] | dis.readShort() & 0xFFFF;
                GameCanvas.def_h[i][2] = dis.readByte();
            }
        } else {
            dis.skip(len - 2);
        }
    }

    /** {@code a.e:(Ljava/io/DataInputStream;)V} — {@code read_def_u}: the 11-column {@code def_u} table (once). */
    public static void read_def_u(DataInputStream dis) throws IOException {
        short len = dis.readShort();
        int n = dis.readShort();
        if (GameCanvas.def_u == null) {
            GameCanvas.def_u = new int[n][11];
            for (int i = 0; i < n; ++i) {
                GameCanvas.def_u[i][0] = dis.readByte() << 16 | dis.readShort();
                GameCanvas.def_u[i][10] = dis.readByte() << 16 | dis.readShort();
                GameCanvas.def_u[i][8] = dis.readByte();
                GameCanvas.def_u[i][3] = dis.readByte();
                GameCanvas.def_u[i][4] = dis.readByte();
                GameCanvas.def_u[i][5] = dis.readByte();
                GameCanvas.def_u[i][6] =
                        (short) dis.readByte() & 0xFFFF | (short) dis.readByte() << 16 & 0xFFFF0000;
                GameCanvas.def_u[i][7] = dis.readByte();
                GameCanvas.def_u[i][9] = dis.readByte();
                GameCanvas.def_u[i][1] =
                        (short) dis.readShort() & 0xFFFF | (short) dis.readByte() << 16 & 0xFFFF0000;
                GameCanvas.def_u[i][2] = dis.readByte();
            }
        } else {
            dis.skip(len - 2);
        }
    }

    /**
     * {@code a.m:(Ljava/io/DataInputStream;)V} — {@code read_def_g}: the 5-column
     * {@code def_g} table (once), tallying the col-1 types into
     * {@code def_g_count_type0}/{@code def_g_count_type1}.
     */
    public static void read_def_g(DataInputStream dis) throws IOException {
        short len = dis.readShort();
        int n = dis.readShort();
        if (GameCanvas.def_g == null) {
            GameCanvas.def_g = new int[n][5];
            for (int i = 0; i < n; ++i) {
                GameCanvas.def_g[i][0] = dis.readByte() << 16 | dis.readShort();
                GameCanvas.def_g[i][1] = dis.readByte();
                GameCanvas.def_g[i][3] = dis.readByte();
                GameCanvas.def_g[i][2] = dis.readByte();
                GameCanvas.def_g[i][4] = dis.readByte();
                if (GameCanvas.def_g[i][1] == 0) {
                    ++GameCanvas.def_g_count_type0;
                    continue;
                }
                if (GameCanvas.def_g[i][1] != 1) {
                    continue;
                }
                ++GameCanvas.def_g_count_type1;
            }
        } else {
            dis.skip(len - 2);
        }
    }

    /**
     * {@code a.f:(Ljava/io/DataInputStream;)V} — {@code read_placement_creatures}:
     * the creature section — per row the def id, spawn tile, worn slots, the
     * flag byte (0x400/0x800/0x1000), the loot-sizing tallies, the two carried
     * entries (kinds 2/3/5), the rolled col-19 stat, the persistent kill-bit
     * replay (a boss re-arms instead of despawning), and the facing byte.
     */
    public static void read_placement_creatures(DataInputStream dis) throws IOException {
        int count = dis.readByte();
        GameCanvas.npc_entities = new int[count][32];
        GameCanvas.creature_aux = new int[count][];
        if (GameCanvas.player_state[11] <= 2) {
            rebuild_tiles = false;
        }
        for (int i = 0; i < count; ++i) {
            GameCanvas.npc_entities[i][11] = dis.readByte();
            int kind = GameCanvas.npc_defs[GameCanvas.npc_entities[i][11]][27];
            if (kind != 9 && (kind < 6 || kind > 8)) {
                rebuild_tiles = true;
            }
            byte bx = dis.readByte();
            byte by = dis.readByte();
            GameCanvas.npc_entities[i][4] = bx * 4096 + 2048;
            GameCanvas.npc_entities[i][5] = by * 4096 + 4095;
            GameCanvas.npc_entities[i][12] =
                    (short) GameCanvas.npc_defs[GameCanvas.npc_entities[i][11]][6] & 0xFFFF
                            | (short) GameCanvas.npc_defs[GameCanvas.npc_entities[i][11]][6] << 16
                                    & 0xFFFF0000;
            GameCanvas.npc_entities[i][14] = dis.readByte();
            GameCanvas.npc_entities[i][15] = dis.readByte();
            byte flags = dis.readByte();
            if ((flags & 1) != 0) {
                int[] row = GameCanvas.npc_entities[i];
                row[13] = row[13] | 0x400;
            }
            if ((flags & 2) != 0) {
                int[] row = GameCanvas.npc_entities[i];
                row[13] = row[13] | 0x800;
            }
            if ((flags & 4) != 0) {
                int[] row = GameCanvas.npc_entities[i];
                row[13] = row[13] | 0x1000;
            }
            if (GameCanvas.npc_entities[i][14] >= 0
                    || GameCanvas.npc_defs[GameCanvas.npc_entities[i][11]][23] >= 0
                            && GameCanvas.npc_entities[i][14] != -2) {
                ++tally_b;
            }
            if (GameCanvas.npc_entities[i][15] >= 0
                    || GameCanvas.npc_defs[GameCanvas.npc_entities[i][11]][24] >= 0
                            && GameCanvas.npc_entities[i][15] != -2) {
                ++tally_b;
            }
            if (GameCanvas.npc_defs[GameCanvas.npc_entities[i][11]][26] >= 0) {
                ++tally_l;
            }
            int weapon_kind = -1;
            if (GameCanvas.npc_entities[i][14] >= 0) {
                weapon_kind = GameCanvas.def_e[GameCanvas.npc_entities[i][14]][15];
            }
            if (GameCanvas.npc_entities[i][15] >= 0 && weapon_kind != 2 && weapon_kind != 3) {
                weapon_kind = GameCanvas.def_e[GameCanvas.npc_entities[i][15]][15];
            }
            if (GameCanvas.npc_defs[GameCanvas.npc_entities[i][11]][23] >= 0
                    && weapon_kind != 2
                    && weapon_kind != 3) {
                weapon_kind = GameCanvas.npc_defs[GameCanvas.npc_entities[i][11]][23];
            }
            if (GameCanvas.npc_defs[GameCanvas.npc_entities[i][11]][24] >= 0
                    && weapon_kind != 2
                    && weapon_kind != 3) {
                weapon_kind = GameCanvas.npc_defs[GameCanvas.npc_entities[i][11]][24];
            }
            if (weapon_kind == 2 || weapon_kind == 3) {
                ++tally_j;
            }
            boolean latched = false;
            for (int j = 0; j < 2; ++j) {
                byte carried = dis.readByte();
                switch (carried) {
                    case 2: {
                        GameCanvas.npc_entities[i][17 + j] =
                                (short) carried & 0xFFFF | (short) dis.readByte() << 16 & 0xFFFF0000;
                        ++tally_j;
                        break;
                    }
                    case 3: {
                        GameCanvas.npc_entities[i][17 + j] =
                                (short) carried & 0xFFFF | (short) dis.readByte() << 16 & 0xFFFF0000;
                        ++tally_k;
                        break;
                    }
                    case 5: {
                        GameCanvas.npc_entities[i][17 + j] =
                                (short) carried & 0xFFFF | (short) dis.readByte() << 16 & 0xFFFF0000;
                        latched = true;
                        ++tally_n;
                        break;
                    }
                    default: {
                        GameCanvas.npc_entities[i][17 + j] = -1;
                    }
                }
                if (GameCanvas.npc_entities[i][17 + j] != -1
                        || GameCanvas.npc_defs[GameCanvas.npc_entities[i][11]][21 + j] == -1) {
                    continue;
                }
                ++tally_j;
            }
            GameCanvas.npc_entities[i][19] = GameCanvas.creature_init(i);
            GameCanvas.npc_entities[i][21] = -1;
            if (GameCanvas.npc_defs[GameCanvas.npc_entities[i][11]][27] == 7
                    || GameCanvas.npc_defs[GameCanvas.npc_entities[i][11]][27] == 8) {
                tally_b += 25;
                tally_j += 25;
                tally_l += 25;
                tally_k += 25;
                tally_c += 4;
            } else {
                ++tally_c;
            }
            if ((GameCanvas.enemies_killed_mask[GameCanvas.player_state[11]] & 1 << i) != 0) {
                if (latched) {
                    GameCanvas.npc_entities[i][14] = -1;
                    GameCanvas.npc_entities[i][15] = -1;
                    GameCanvas.npc_entities[i][19] = 0;
                    if ((short) (GameCanvas.npc_entities[i][17] & 0xFFFF) != 5) {
                        GameCanvas.npc_entities[i][17] = -1;
                    }
                    if ((short) (GameCanvas.npc_entities[i][18] & 0xFFFF) != 5) {
                        GameCanvas.npc_entities[i][18] = -1;
                    }
                    int[] row = GameCanvas.npc_entities[i];
                    row[12] = row[12] & 0xFFFF0000;
                    int[] row2 = GameCanvas.npc_entities[i];
                    row2[12] = row2[12] | 0xFFFF;
                    int map = GameCanvas.player_state[11];
                    GameCanvas.enemies_killed_mask[map] =
                            GameCanvas.enemies_killed_mask[map] & ~(1 << i);
                } else {
                    int[] row = GameCanvas.npc_entities[i];
                    row[3] = row[3] | 0x10000;
                    GameCanvas.npc_entities[i][0] = -1;
                }
            }
            int[] row = GameCanvas.npc_entities[i];
            row[27] = row[27] & 0xFFFF0000;
            int[] row2 = GameCanvas.npc_entities[i];
            row2[27] = row2[27] | (short) dis.readByte() & 0xFFFF;
            if (GameCanvas.player_state[11] > 2 || kind != 9) {
                continue;
            }
            int[] row3 = GameCanvas.npc_entities[i];
            row3[3] = row3[3] | 0x10000;
        }
    }

    /**
     * {@code a.g:(Ljava/io/DataInputStream;)V} — {@code read_placement_objects}:
     * the 7-column object table, sized {@code count + tally_j + 15}; per row the
     * id, two packed byte-pairs, a type byte, and the consumed flag from the
     * per-level bitmask {@code level_bitmask_o}.
     */
    public static void read_placement_objects(DataInputStream dis) throws IOException {
        int count = dis.readByte();
        GameCanvas.placement_objects = new int[count + tally_j + 15][7];
        GameCanvas.clear_placement_table(GameCanvas.placement_objects);
        for (int i = 0; i < count; ++i) {
            GameCanvas.placement_objects[i][4] = dis.readByte();
            GameCanvas.placement_objects[i][0] =
                    (short) dis.readByte() & 0xFFFF | (short) dis.readByte() << 16 & 0xFFFF0000;
            GameCanvas.placement_objects[i][5] =
                    (short) dis.readByte() & 0xFFFF | (short) dis.readByte() << 16 & 0xFFFF0000;
            GameCanvas.placement_objects[i][6] = dis.readByte();
            if (GameCanvas.player_state[11] < 0
                    || (GameCanvas.level_bitmask_o[GameCanvas.player_state[11]] & 1 << i) == 0) {
                continue;
            }
            int[] row = GameCanvas.placement_objects[i];
            row[3] = row[3] | 0x10000;
        }
    }

    /**
     * {@code a.a:(Ljava/io/DataInputStream;)V} — {@code read_placement_items}:
     * the 6-column item table, sized {@code count + tally_n}; stamps
     * {@code placement_item_count}; the consumed flag comes from
     * {@code level_bitmask_k}.
     */
    public static void read_placement_items(DataInputStream dis) throws IOException {
        int count = dis.readByte();
        placement_item_count = count;
        GameCanvas.placement_items = new int[count + tally_n][6];
        GameCanvas.clear_placement_table(GameCanvas.placement_items);
        for (int i = 0; i < count; ++i) {
            GameCanvas.placement_items[i][4] = dis.readByte();
            GameCanvas.placement_items[i][0] =
                    (short) dis.readByte() & 0xFFFF | (short) dis.readByte() << 16 & 0xFFFF0000;
            GameCanvas.placement_items[i][5] =
                    (short) dis.readByte() & 0xFFFF | (short) dis.readByte() << 16 & 0xFFFF0000;
            if (GameCanvas.player_state[11] < 0
                    || (GameCanvas.level_bitmask_k[GameCanvas.player_state[11]] & 1 << i) == 0) {
                continue;
            }
            int[] row = GameCanvas.placement_items[i];
            row[3] = row[3] | 0x10000;
        }
    }

    /**
     * {@code a.a:(Ljava/io/DataInputStream;I)V} — {@code read_placement_category}:
     * one of the three category tables (0 -> {@code placement_category_0} sized
     * {@code + tally_b + 15}, type bit 6, bitmask t; 1 -> {@code
     * placement_category_1} sized {@code + tally_l + 15}, bit 7, bitmask m; 2 ->
     * {@code placement_category_2} sized {@code + tally_k + 15}, bit 13, bitmask
     * j); per row the id, two packed byte-pairs, the 0x20000 flag byte, the
     * def-applied seed, and the consumed flag.
     */
    public static void read_placement_category(DataInputStream dis, int category)
            throws IOException {
        int count = dis.readByte();
        int[][] table = null;
        int[] bitmask = null;
        int type_bit = 0;
        switch (category) {
            case 0: {
                GameCanvas.placement_category_0 = new int[count + tally_b + 15][9];
                table = GameCanvas.placement_category_0;
                type_bit = 6;
                bitmask = GameCanvas.level_bitmask_t;
                break;
            }
            case 1: {
                GameCanvas.placement_category_1 = new int[count + tally_l + 15][9];
                table = GameCanvas.placement_category_1;
                type_bit = 7;
                bitmask = GameCanvas.level_bitmask_m;
                break;
            }
            case 2: {
                GameCanvas.placement_category_2 = new int[count + tally_k + 15][8];
                table = GameCanvas.placement_category_2;
                type_bit = 13;
                bitmask = GameCanvas.level_bitmask_j;
            }
        }
        GameCanvas.clear_placement_table(table);
        for (int i = 0; i < count; ++i) {
            table[i][4] = dis.readByte();
            table[i][0] =
                    (short) dis.readByte() & 0xFFFF | (short) dis.readByte() << 16 & 0xFFFF0000;
            table[i][5] =
                    (short) dis.readByte() & 0xFFFF | (short) dis.readByte() << 16 & 0xFFFF0000;
            if (dis.readByte() == 1) {
                int[] row = table[i];
                row[3] = row[3] | 0x20000;
            }
            int[] row = table[i];
            row[3] = row[3] | 1 << type_bit;
            apply_placement_category_def(table[i][4], (table[i][3] & 0x20000) != 0, table[i]);
            if (GameCanvas.player_state[11] < 0
                    || (bitmask[GameCanvas.player_state[11]] & 1 << i) == 0) {
                continue;
            }
            int[] row2 = table[i];
            row2[3] = row2[3] | 0x10000;
        }
    }

    /**
     * {@code a.h:(Ljava/io/DataInputStream;)V} — {@code read_placement_exits}: the
     * 11-column exit/portal table — per record a fixed 9-byte frame (id, four tile
     * bytes, cols 6/7, the type byte into col 8's low with its argument high),
     * then the type-derived state: a non-positive type seeds a random animation
     * phase from the sprite frame count; type 4/5 packs the col-6 height into
     * col 8's top byte, rolls the door mask, stamps the per-map instance id
     * (tally_e, stepped by 2) and — replayed from the level bitmask — the
     * held-open frame (type 5 also hiding + raising {@code world_flag_n});
     * type 8 counts a container; finally the scaled tile/offset packs and the
     * degenerate-sprite hide.
     */
    public static void read_placement_exits(DataInputStream dis) throws IOException {
        int count = dis.readByte();
        GameCanvas.placement_exits = new int[count][11];
        for (int i = 0; i < count; ++i) {
            int frames;
            int at;
            GameCanvas.placement_exits[i][4] = dis.readByte();
            byte bx = dis.readByte();
            byte by = dis.readByte();
            byte ox = dis.readByte();
            byte oy = dis.readByte();
            GameCanvas.placement_exits[i][6] = dis.readByte();
            GameCanvas.placement_exits[i][7] = dis.readByte();
            byte kind = dis.readByte();
            byte karg = dis.readByte();
            GameCanvas.placement_exits[i][8] =
                    (short) kind & 0xFFFF | (short) karg << 16 & 0xFFFF0000;
            if (kind > 0) {
                if (kind == 4 || kind == 5) {
                    frames = GameCanvas.placement_exits[i][6];
                    int[] pack = GameCanvas.placement_exits[i];
                    pack[8] = pack[8] & 0xFFFFFF;
                    int[] pack2 = GameCanvas.placement_exits[i];
                    pack2[8] = pack2[8] | (byte) frames << 24 & 0xFF000000;
                    GameCanvas.placement_exits[i][6] = 0;
                    ++tally_c;
                    at = GameCanvas.random_door_mask(frames);
                    int[] mask = GameCanvas.placement_exits[i];
                    mask[9] = mask[9] & 0xFFFF;
                    int[] mask2 = GameCanvas.placement_exits[i];
                    mask2[9] = mask2[9] | (short) at << 16 & 0xFFFF0000;
                    if (GameCanvas.player_state[11] >= 0
                            && (GameCanvas.level_bitmask_n[GameCanvas.player_state[11]] & 1 << tally_e)
                                    != 0) {
                        int held =
                                GameCanvas.sprite_meta[
                                                GameCanvas.def_w[GameCanvas.placement_exits[i][4]][1] * 11
                                                        + 5]
                                        - 1;
                        int[] frame = GameCanvas.placement_exits[i];
                        frame[10] = frame[10] & 0xFFFF0000;
                        int[] frame2 = GameCanvas.placement_exits[i];
                        frame2[10] = frame2[10] | (short) held & 0xFFFF;
                        if (kind == 5) {
                            int[] hide = GameCanvas.placement_exits[i];
                            hide[3] = hide[3] | 0x8000;
                            GameCanvas.world_flag_n = true;
                        }
                    }
                    int[] slot = GameCanvas.placement_exits[i];
                    slot[8] = slot[8] & 0xFFFF00FF;
                    int[] slot2 = GameCanvas.placement_exits[i];
                    slot2[8] = slot2[8] | (byte) tally_e << 8 & 0xFF00;
                    tally_e += 2;
                } else if (kind == 8) {
                    ++tally_c;
                }
            } else {
                frames =
                        GameCanvas.sprite_meta[
                                GameCanvas.def_w[GameCanvas.placement_exits[i][4]][1] * 11 + 5];
                if (frames > 1) {
                    int[] phase = GameCanvas.placement_exits[i];
                    phase[10] = phase[10] & 0xFFFF0000;
                    int[] phase2 = GameCanvas.placement_exits[i];
                    phase2[10] = phase2[10] | (short) GameShell.random_below(frames) & 0xFFFF;
                    GameCanvas.mark_entity_anim_dirty(GameCanvas.placement_exits[i], true);
                }
            }
            int[] on = GameCanvas.placement_exits[i];
            on[10] = on[10] & 0xFFFFFF;
            int[] on2 = GameCanvas.placement_exits[i];
            on2[10] = on2[10] | 0x1000000;
            frames = (bx << 12) + (ox << 12) / tile_cell_width + 2048;
            at =
                    (by << 12)
                            - (oy << 12) / tile_cell_width
                            + 4096
                            + GameCanvas.placement_exits[i][6] * 4096
                            - 1;
            GameCanvas.placement_exits[i][0] =
                    (short) (frames >> 12) & 0xFFFF | (short) (at >> 12) << 16 & 0xFFFF0000;
            GameCanvas.placement_exits[i][5] =
                    (short) (frames % 4096) & 0xFFFF | (short) (at % 4096) << 16 & 0xFFFF0000;
            if (GameCanvas.def_w[GameCanvas.placement_exits[i][4]][2]
                    != GameCanvas.def_w[GameCanvas.placement_exits[i][4]][3]) {
                continue;
            }
            int[] hide = GameCanvas.placement_exits[i];
            hide[3] = hide[3] | 0x8000;
        }
    }

    /**
     * {@code a.n:(Ljava/io/DataInputStream;)V} — {@code read_placement_markers}:
     * the 6-column marker table; the consumed flag comes from
     * {@code level_bitmask_p}.
     */
    public static void read_placement_markers(DataInputStream dis) throws IOException {
        int count = dis.readByte();
        GameCanvas.placement_markers = new int[count][6];
        GameCanvas.clear_placement_table(GameCanvas.placement_markers);
        for (int i = 0; i < count; ++i) {
            GameCanvas.placement_markers[i][4] = dis.readByte();
            GameCanvas.placement_markers[i][0] =
                    (short) dis.readByte() & 0xFFFF | (short) dis.readByte() << 16 & 0xFFFF0000;
            GameCanvas.placement_markers[i][5] =
                    (short) dis.readByte() & 0xFFFF | (short) dis.readByte() << 16 & 0xFFFF0000;
            if (GameCanvas.player_state[11] < 0
                    || (GameCanvas.level_bitmask_p[GameCanvas.player_state[11]] & 1 << i) == 0) {
                continue;
            }
            int[] row = GameCanvas.placement_markers[i];
            row[3] = row[3] | 0x10000;
        }
    }

    /**
     * {@code a.k:(Ljava/io/DataInputStream;)V} — {@code read_placement_triggers}:
     * the 7-column trigger table — the type byte, the armed flag (col 1 = 1), the
     * per-type argument shapes (8/13/18: four bytes; 3/11: byte + short; 12: byte
     * + short + byte; 4/9: short; 14: short + two bytes), and the script id.
     */
    public static void read_placement_triggers(DataInputStream dis) throws IOException {
        int count = dis.readByte();
        GameCanvas.triggers = new int[count][7];
        for (int i = 0; i < count; ++i) {
            GameCanvas.triggers[i][0] = dis.readByte();
            GameCanvas.triggers[i][1] = 1;
            switch (GameCanvas.triggers[i][0]) {
                case 8:
                case 13:
                case 18: {
                    GameCanvas.triggers[i][2] = dis.readByte();
                    GameCanvas.triggers[i][3] = dis.readByte();
                    GameCanvas.triggers[i][4] = dis.readByte();
                    GameCanvas.triggers[i][5] = dis.readByte();
                    break;
                }
                case 3:
                case 11: {
                    GameCanvas.triggers[i][2] = dis.readByte();
                    GameCanvas.triggers[i][3] = dis.readShort();
                    break;
                }
                case 12: {
                    GameCanvas.triggers[i][2] = dis.readByte();
                    GameCanvas.triggers[i][3] = dis.readShort();
                    GameCanvas.triggers[i][4] = dis.readByte();
                    break;
                }
                case 4:
                case 9: {
                    GameCanvas.triggers[i][2] = dis.readShort();
                    break;
                }
                case 14: {
                    GameCanvas.triggers[i][2] = dis.readShort();
                    GameCanvas.triggers[i][3] = dis.readByte();
                    GameCanvas.triggers[i][4] = dis.readByte();
                }
            }
            GameCanvas.triggers[i][6] = dis.readByte();
        }
    }

    /**
     * {@code a.j:(Ljava/io/DataInputStream;)V} — {@code read_placement_blobs}: the
     * per-map byte-script blobs, each a length-prefixed byte block.
     */
    public static void read_placement_blobs(DataInputStream dis) throws IOException {
        int count = dis.readByte();
        GameCanvas.placement_blobs = new byte[count][];
        for (int i = 0; i < count; ++i) {
            short len = dis.readShort();
            GameCanvas.placement_blobs[i] = new byte[len];
            dis.read(GameCanvas.placement_blobs[i], 0, len);
        }
    }

    /**
     * {@code a.a:(IZ[I)V} — {@code apply_placement_category_def}: stamp the def id
     * (col 4), clear the loot slots (cols 6/7), copy a def_e/def_p-linked def's
     * col-10 datum into col 8, and roll the loot when {@code flagged}.
     */
    public static void apply_placement_category_def(int id, boolean flagged, int[] row) {
        row[4] = id;
        row[6] = -1;
        row[7] = -1;
        if ((row[3] & 0x40) != 0 || (row[3] & 0x80) != 0) {
            row[8] = GameCanvas.entity_descriptor(row)[10];
        }
        if (flagged) {
            roll_placement_loot(row);
        }
    }

    /**
     * {@code a.c:([I)V} — {@code roll_placement_loot}: roll a category record's
     * two loot slots (cols 6/7) from the {@code def_g} pool, then flag the row
     * generated (0x20000). The budget seeds from {@code player_state[18]} floored
     * at 5; the flag bit picks the pool index; a 0..100 roll picks slot 6, slot 7,
     * or both (chaining the residual budget).
     */
    public static void roll_placement_loot(int[] row) {
        int seed = GameCanvas.player_state[18];
        int budget = seed < 5 ? 5 : seed;
        int pool = 0;
        if ((row[3] & 0x40) != 0) {
            pool = 0;
        } else if ((row[3] & 0x80) != 0) {
            pool = 1;
        } else if ((row[3] & 0x2000) != 0) {
            pool = 2;
        }
        int roll = GameShell.random_in_range(0, 100);
        if (roll < 50) {
            combat_roll(row, budget, 1, pool, 6);
        } else if (roll < 75) {
            combat_roll(row, budget, 0, pool, 7);
        } else {
            int residual = combat_roll(row, budget, 1, pool, 6);
            combat_roll(row, residual, 0, pool, 7);
        }
        row[3] |= 0x20000;
    }

    /**
     * {@code a.b:([IIIII)I} — {@code combat_roll}: pick one {@code def_g} affix of
     * kind {@code kind} whose pool bit matches, roll its magnitude against the
     * budget (capped at 10), pack {@code magnitude|def<<16} into {@code row[slot]},
     * and return the residual budget (0 when nothing rolled).
     */
    public static int combat_roll(int[] row, int budget, int kind, int pool, int slot) {
        int matches = 0;
        int cap = budget;
        if (budget > 10) {
            cap = 10;
        } else if (cap <= 0) {
            return 0;
        }
        for (int i = 0; i < GameCanvas.def_g.length; i++) {
            if ((GameCanvas.def_g[i][4] & 1 << pool) != 0 && GameCanvas.def_g[i][1] == kind) {
                matches++;
            }
        }
        if (matches <= 0) {
            return 0;
        }
        int target = GameShell.random_in_range(1, matches);
        int seen = 0;
        for (int i = 0; i < GameCanvas.def_g.length; i++) {
            if ((GameCanvas.def_g[i][4] & 1 << pool) != 0 && GameCanvas.def_g[i][1] == kind) {
                seen++;
                if (seen == target) {
                    int magnitude = GameShell.random_in_range(1, cap) * GameCanvas.def_g[i][2];
                    row[slot] = (short) magnitude & 0xFFFF | (short) i << 16 & 0xFFFF0000;
                    return budget - magnitude;
                }
            }
        }
        return 0;
    }

    /**
     * {@code a.b:(I)V} — {@code equipment_roll}: materialize a creature's packed
     * weapon, secondary, carried-object, quest-item, and counted-object slots into
     * their runtime placement tables.
     */
    public static void equipment_roll(int npc) {
        int[] entity = GameCanvas.npc_entities[npc];
        int[] def = GameCanvas.npc_defs[entity[11]];
        if ((short) (entity[12] & 0xFFFF) > 0) {
            for (int hand = 0; hand < 2; ++hand) {
                int slot = GameCanvas.free_instance_row(GameCanvas.placement_category_0);
                if (entity[14 + hand] >= 0) {
                    apply_placement_category_def(
                            entity[14 + hand],
                            (entity[13] & 1 << 10 + hand) != 0,
                            GameCanvas.placement_category_0[slot]);
                } else if (def[23 + hand] >= 0 && entity[14 + hand] != -2) {
                    if (!roll_worn_item(
                            npc,
                            def[23 + hand],
                            (entity[13] & 1 << 10 + hand) != 0,
                            slot)) {
                        slot = -1;
                    }
                } else {
                    slot = -1;
                }
                if (slot >= 0
                        && (GameCanvas.def_e[GameCanvas.placement_category_0[slot][4]][15] == 2
                                || GameCanvas.def_e[GameCanvas.placement_category_0[slot][4]][15]
                                        == 3)) {
                    entity[28] = 20;
                }
                entity[14 + hand] = slot;
            }
            if (def[26] >= 0) {
                int slot = GameCanvas.free_instance_row(GameCanvas.placement_category_1);
                apply_placement_category_def(
                        def[26],
                        (entity[13] & 0x1000) != 0,
                        GameCanvas.placement_category_1[slot]);
                entity[16] = slot;
            }
        }
        for (int carried = 0; carried < 2; ++carried) {
            if (entity[17 + carried] >= 0) {
                int kind = (short) (entity[17 + carried] & 0xFFFF);
                short linkedDef = (short) ((entity[17 + carried] & 0xFFFF0000) >> 16);
                if (kind == 3) {
                    materialize_npc_category2(npc, 17 + carried, linkedDef);
                    continue;
                }
                if (kind == 2) {
                    materialize_npc_object(npc, 17 + carried, linkedDef, 1);
                    continue;
                }
                if (kind != 5) continue;
                int slot = GameCanvas.free_instance_row(GameCanvas.placement_items);
                GameCanvas.placement_items[slot][4] = linkedDef;
                int column = 17 + carried;
                entity[column] = entity[column] & 0xFFFF;
                int column2 = 17 + carried;
                entity[column2] = entity[column2] | (short) slot << 16 & 0xFFFF0000;
                continue;
            }
            if ((short) (entity[12] & 0xFFFF) <= 0 || entity[17 + carried] == -2) continue;
            if (def[21 + carried] >= 0) {
                materialize_npc_object(npc, 17 + carried, def[21 + carried], 1);
                continue;
            }
            if (def[21 + carried] != -2) continue;
            int allowCategory2 = (def[13] & 0x400) != 0 ? 1 : 0;
            short allowObject = (def[13] & 0x200) != 0 ? (short) 1 : 0;
            if (allowObject != 0 && allowCategory2 != 0) {
                int roll = GameShell.random_below(100);
                if (roll >= 70) {
                    materialize_npc_category2(
                            npc, 17 + carried, GameShell.random_below(GameCanvas.def_h.length - 1));
                    continue;
                }
                if (roll >= 40) {
                    materialize_npc_object(
                            npc,
                            17 + carried,
                            GameShell.random_in_range(3, GameCanvas.def_r.length - 1),
                            1);
                    continue;
                }
                entity[17 + carried] = -1;
                continue;
            }
            if (allowObject != 0) {
                materialize_npc_object(
                        npc,
                        17 + carried,
                        GameShell.random_in_range(3, GameCanvas.def_r.length - 1),
                        1);
                continue;
            }
            if (allowCategory2 == 0) continue;
            int bound = 0;
            for (int candidate = GameCanvas.def_h.length - 1; candidate >= 0; --candidate) {
                if ((GameCanvas.def_h[candidate][3] & 1) != 0) continue;
                bound = candidate;
                break;
            }
            materialize_npc_category2(npc, 17 + carried, GameShell.random_below(bound));
        }
        if (GameCanvas.npc_entities[npc][19] > 0 && (short) (entity[12] & 0xFFFF) > 0) {
            GameCanvas.npc_entities[npc][19] =
                    materialize_npc_object(npc, 19, 0, GameCanvas.npc_entities[npc][19]);
        }
    }

    /**
     * {@code a.a:(IIZI)Z} — {@code roll_worn_item}: roll creature {@code who} a random
     * eligible {@code def_e} weapon of class {@code weaponClass} (col 15) into the free
     * {@code placement_category_0} instance row {@code slot}. First counts the wieldable
     * candidates (col-3 bit 1 clear, and — for the two level-gated kinds, {@code def_e}
     * col-10 low short 0/1 — the creature's def col 7/8 meets the weapon's required level
     * = the col-10 high short); if any exist, picks the {@code HG.b(1, count)}-th and
     * stamps the instance row (col 4 = the def_e index, cols 6/7 = -1, col 8 = the
     * weapon's col 10), rolling the socketed runes ({@link #roll_placement_loot}) when
     * {@code rollRunes}. Returns whether any eligible weapon existed. Run by the equipment
     * roll {@code a.b(i)} for each empty weapon hand whose def carries a random-weapon
     * spec (col 23/24).
     */
    public static boolean roll_worn_item(int who, int weaponClass, boolean rollRunes, int slot) {
        if (weaponClass < 0) {
            return false;
        }
        int count = 0;
        for (int i = 0; i < GameCanvas.def_e.length; ++i) {
            int eligible = 0;
            if ((GameCanvas.def_e[i][3] & 1) != 0) {
                eligible = 0;
            } else if ((short) (GameCanvas.def_e[i][10] & 0xFFFF) == 0) {
                eligible =
                        GameCanvas.npc_defs[GameCanvas.npc_entities[who][11]][7]
                                        >= (short) ((GameCanvas.def_e[i][10] & 0xFFFF0000) >> 16)
                                ? 1
                                : 0;
            } else if ((short) (GameCanvas.def_e[i][10] & 0xFFFF) == 1) {
                eligible =
                        GameCanvas.npc_defs[GameCanvas.npc_entities[who][11]][8]
                                        >= (short) ((GameCanvas.def_e[i][10] & 0xFFFF0000) >> 16)
                                ? 1
                                : 0;
            }
            if (GameCanvas.def_e[i][15] == weaponClass && eligible != 0) {
                ++count;
            }
        }
        if (count <= 0) {
            return false;
        }
        int pick = GameShell.random_in_range(1, count);
        count = 1;
        for (int i = 0; i < GameCanvas.def_e.length; ++i) {
            int eligible = 0;
            if ((GameCanvas.def_e[i][3] & 1) != 0) {
                eligible = 0;
            } else if ((short) (GameCanvas.def_e[i][10] & 0xFFFF) == 0) {
                eligible =
                        GameCanvas.npc_defs[GameCanvas.npc_entities[who][11]][7]
                                        >= (short) ((GameCanvas.def_e[i][10] & 0xFFFF0000) >> 16)
                                ? 1
                                : 0;
            } else if ((short) (GameCanvas.def_e[i][10] & 0xFFFF) == 1) {
                eligible =
                        GameCanvas.npc_defs[GameCanvas.npc_entities[who][11]][8]
                                        >= (short) ((GameCanvas.def_e[i][10] & 0xFFFF0000) >> 16)
                                ? 1
                                : 0;
            }
            if (GameCanvas.def_e[i][15] == weaponClass && eligible != 0) {
                if (count == pick) {
                    GameCanvas.placement_category_0[slot][4] = i;
                    GameCanvas.placement_category_0[slot][6] = -1;
                    GameCanvas.placement_category_0[slot][7] = -1;
                    GameCanvas.placement_category_0[slot][8] = GameCanvas.def_e[i][10];
                    if (rollRunes) {
                        roll_placement_loot(GameCanvas.placement_category_0[slot]);
                    }
                }
                ++count;
            }
        }
        return true;
    }

    /**
     * {@code a.b:(IIII)I} — {@code materialize_npc_object}: claim an object row,
     * stamp its definition/count, and rewrite an NPC column as a kind-2 link.
     */
    public static int materialize_npc_object(int npc, int column, int def, int count) {
        int slot = GameCanvas.free_instance_row(GameCanvas.placement_objects);
        GameCanvas.placement_objects[slot][4] = def;
        GameCanvas.placement_objects[slot][6] = count;
        int[] row = GameCanvas.npc_entities[npc];
        row[column] = row[column] & 0xFFFF;
        int[] row2 = GameCanvas.npc_entities[npc];
        row2[column] = row2[column] | (short) slot << 16 & 0xFFFF0000;
        int[] row3 = GameCanvas.npc_entities[npc];
        row3[column] = row3[column] & 0xFFFF0000;
        int[] row4 = GameCanvas.npc_entities[npc];
        row4[column] = row4[column] | 2;
        return slot;
    }

    /**
     * {@code a.b:(III)V} — {@code materialize_npc_category2}: claim a category-2
     * row, stamp its definition, link it from the NPC, and optionally roll loot.
     */
    public static void materialize_npc_category2(int npc, int column, int def) {
        int slot = GameCanvas.free_instance_row(GameCanvas.placement_category_2);
        GameCanvas.placement_category_2[slot][4] = def;
        GameCanvas.placement_category_2[slot][6] = -1;
        GameCanvas.placement_category_2[slot][7] = -1;
        int[] row = GameCanvas.npc_entities[npc];
        row[column] = row[column] & 0xFFFF;
        int[] row2 = GameCanvas.npc_entities[npc];
        row2[column] = row2[column] | (short) slot << 16 & 0xFFFF0000;
        if (GameShell.random_below(100)
                <= GameCanvas.npc_defs[GameCanvas.npc_entities[npc][11]][25]) {
            roll_placement_loot(GameCanvas.placement_category_2[slot]);
        }
    }

    /**
     * {@code a.o:()V} — {@code build_entity_table}: assemble the master entity
     * table {@code entities} — the player record first (col 2 = 0, link cleared,
     * flags 0x10|4|8 rebuilt), then every placement/level table's rows aliased in
     * with col 2 = (running index | source row << 16), col 1 = -1, and the
     * per-source category flag — and finally register everything not flagged
     * 0x10000 into the spatial grid at its combat position.
     */
    public static void build_entity_table() {
        int i;
        int at = 0;
        at = 1 + GameCanvas.npc_entities.length;
        at += GameCanvas.placement_exits.length;
        at += GameCanvas.placement_category_0.length;
        at += GameCanvas.placement_category_1.length;
        at += GameCanvas.placement_objects.length;
        at += GameCanvas.placement_items.length;
        at += GameCanvas.placement_category_2.length;
        at += GameCanvas.placement_markers.length;
        at += GameCanvas.table_j.length;
        at += GameCanvas.table_o.length;
        entities = new int[at += GameCanvas.table_v.length][];
        at = 0;
        entities[0] = GameCanvas.player_state;
        GameCanvas.player_state[2] = GameCanvas.player_state[2] & 0xFFFF0000;
        GameCanvas.player_state[2] = GameCanvas.player_state[2] | 0;
        GameCanvas.player_state[2] = GameCanvas.player_state[2] & 0xFFFF;
        GameCanvas.player_state[2] = GameCanvas.player_state[2] | 0;
        GameCanvas.player_state[1] = -1;
        GameCanvas.player_state[3] = 0;
        GameCanvas.player_state[3] = GameCanvas.player_state[3] | 0x10;
        GameCanvas.player_state[3] = GameCanvas.player_state[3] | 4;
        GameCanvas.player_state[3] = GameCanvas.player_state[3] | 8;
        ++at;
        for (i = 0; i < GameCanvas.npc_entities.length; ++i) {
            entities[at] = GameCanvas.npc_entities[i];
            int[] row = entities[at];
            row[2] = row[2] & 0xFFFF0000;
            int[] row2 = entities[at];
            row2[2] = row2[2] | (short) at & 0xFFFF;
            int[] row3 = entities[at];
            row3[2] = row3[2] & 0xFFFF;
            int[] row4 = entities[at];
            row4[2] = row4[2] | (short) i << 16 & 0xFFFF0000;
            entities[at][1] = -1;
            int[] row5 = entities[at];
            row5[3] = row5[3] | 0x20;
            int[] row6 = entities[at];
            row6[3] = row6[3] | 8;
            int[] row7 = entities[at];
            row7[3] = row7[3] | 4;
            ++at;
        }
        for (i = 0; i < GameCanvas.placement_exits.length; ++i) {
            entities[at] = GameCanvas.placement_exits[i];
            int[] row = entities[at];
            row[2] = row[2] & 0xFFFF0000;
            int[] row2 = entities[at];
            row2[2] = row2[2] | (short) at & 0xFFFF;
            int[] row3 = entities[at];
            row3[2] = row3[2] & 0xFFFF;
            int[] row4 = entities[at];
            row4[2] = row4[2] | (short) i << 16 & 0xFFFF0000;
            entities[at][1] = -1;
            int[] row5 = entities[at];
            row5[3] = row5[3] | 0x1000;
            ++at;
        }
        for (i = 0; i < GameCanvas.placement_category_0.length; ++i) {
            entities[at] = GameCanvas.placement_category_0[i];
            int[] row = entities[at];
            row[2] = row[2] & 0xFFFF0000;
            int[] row2 = entities[at];
            row2[2] = row2[2] | (short) at & 0xFFFF;
            int[] row3 = entities[at];
            row3[2] = row3[2] & 0xFFFF;
            int[] row4 = entities[at];
            row4[2] = row4[2] | (short) i << 16 & 0xFFFF0000;
            entities[at][1] = -1;
            int[] row5 = entities[at];
            row5[3] = row5[3] | 0x40;
            ++at;
        }
        for (i = 0; i < GameCanvas.placement_category_1.length; ++i) {
            entities[at] = GameCanvas.placement_category_1[i];
            int[] row = entities[at];
            row[2] = row[2] & 0xFFFF0000;
            int[] row2 = entities[at];
            row2[2] = row2[2] | (short) at & 0xFFFF;
            int[] row3 = entities[at];
            row3[2] = row3[2] & 0xFFFF;
            int[] row4 = entities[at];
            row4[2] = row4[2] | (short) i << 16 & 0xFFFF0000;
            entities[at][1] = -1;
            int[] row5 = entities[at];
            row5[3] = row5[3] | 0x80;
            ++at;
        }
        for (i = 0; i < GameCanvas.placement_objects.length; ++i) {
            entities[at] = GameCanvas.placement_objects[i];
            int[] row = entities[at];
            row[2] = row[2] & 0xFFFF0000;
            int[] row2 = entities[at];
            row2[2] = row2[2] | (short) at & 0xFFFF;
            int[] row3 = entities[at];
            row3[2] = row3[2] & 0xFFFF;
            int[] row4 = entities[at];
            row4[2] = row4[2] | (short) i << 16 & 0xFFFF0000;
            entities[at][1] = -1;
            int[] row5 = entities[at];
            row5[3] = row5[3] | 0x100;
            ++at;
        }
        for (i = 0; i < GameCanvas.placement_items.length; ++i) {
            entities[at] = GameCanvas.placement_items[i];
            int[] row = entities[at];
            row[2] = row[2] & 0xFFFF0000;
            int[] row2 = entities[at];
            row2[2] = row2[2] | (short) at & 0xFFFF;
            int[] row3 = entities[at];
            row3[2] = row3[2] & 0xFFFF;
            int[] row4 = entities[at];
            row4[2] = row4[2] | (short) i << 16 & 0xFFFF0000;
            entities[at][1] = -1;
            int[] row5 = entities[at];
            row5[3] = row5[3] | 0x200;
            ++at;
        }
        for (i = 0; i < GameCanvas.placement_category_2.length; ++i) {
            entities[at] = GameCanvas.placement_category_2[i];
            int[] row = entities[at];
            row[2] = row[2] & 0xFFFF0000;
            int[] row2 = entities[at];
            row2[2] = row2[2] | (short) at & 0xFFFF;
            int[] row3 = entities[at];
            row3[2] = row3[2] & 0xFFFF;
            int[] row4 = entities[at];
            row4[2] = row4[2] | (short) i << 16 & 0xFFFF0000;
            entities[at][1] = -1;
            int[] row5 = entities[at];
            row5[3] = row5[3] | 0x2000;
            ++at;
        }
        for (i = 0; i < GameCanvas.placement_markers.length; ++i) {
            entities[at] = GameCanvas.placement_markers[i];
            int[] row = entities[at];
            row[2] = row[2] & 0xFFFF0000;
            int[] row2 = entities[at];
            row2[2] = row2[2] | (short) at & 0xFFFF;
            int[] row3 = entities[at];
            row3[2] = row3[2] & 0xFFFF;
            int[] row4 = entities[at];
            row4[2] = row4[2] | (short) i << 16 & 0xFFFF0000;
            entities[at][1] = -1;
            int[] row5 = entities[at];
            row5[3] = row5[3] | 0x400;
            ++at;
        }
        for (i = 0; i < GameCanvas.table_j.length; ++i) {
            entities[at] = GameCanvas.table_j[i];
            int[] row = entities[at];
            row[2] = row[2] & 0xFFFF0000;
            int[] row2 = entities[at];
            row2[2] = row2[2] | (short) at & 0xFFFF;
            int[] row3 = entities[at];
            row3[2] = row3[2] & 0xFFFF;
            int[] row4 = entities[at];
            row4[2] = row4[2] | (short) i << 16 & 0xFFFF0000;
            entities[at][1] = -1;
            int[] row5 = entities[at];
            row5[3] = row5[3] | 0x800;
            int[] row6 = entities[at];
            row6[3] = row6[3] | 8;
            int[] row7 = entities[at];
            row7[3] = row7[3] | 0x10000;
            ++at;
        }
        for (i = 0; i < GameCanvas.table_o.length; ++i) {
            entities[at] = GameCanvas.table_o[i];
            int[] row = entities[at];
            row[2] = row[2] & 0xFFFF0000;
            int[] row2 = entities[at];
            row2[2] = row2[2] | (short) at & 0xFFFF;
            int[] row3 = entities[at];
            row3[2] = row3[2] & 0xFFFF;
            int[] row4 = entities[at];
            row4[2] = row4[2] | (short) i << 16 & 0xFFFF0000;
            entities[at][1] = -1;
            int[] row5 = entities[at];
            row5[3] = row5[3] | 0x40000;
            int[] row6 = entities[at];
            row6[3] = row6[3] | 8;
            int[] row7 = entities[at];
            row7[3] = row7[3] | 0x8000;
            int[] row8 = entities[at];
            row8[3] = row8[3] | 0x10000;
            ++at;
        }
        for (i = 0; i < GameCanvas.table_v.length; ++i) {
            entities[at] = GameCanvas.table_v[i];
            int[] row = entities[at];
            row[2] = row[2] & 0xFFFF0000;
            int[] row2 = entities[at];
            row2[2] = row2[2] | (short) at & 0xFFFF;
            int[] row3 = entities[at];
            row3[2] = row3[2] & 0xFFFF;
            int[] row4 = entities[at];
            row4[2] = row4[2] | (short) i << 16 & 0xFFFF0000;
            entities[at][1] = -1;
            int[] row5 = entities[at];
            row5[3] = row5[3] | 0x4000;
            int[] row6 = entities[at];
            row6[3] = row6[3] | 8;
            ++at;
        }
        for (i = 0; i < at; ++i) {
            if ((entities[i][3] & 0x10000) != 0) {
                continue;
            }
            int pos = combat_position(entities[i]);
            place_entity(entities[i], (short) (pos & 0xFFFF), (short) ((pos & 0xFFFF0000) >> 16));
        }
    }

    /**
     * {@code a.l:()V} — {@code build_region_track} (behavioral name; the body is
     * {@code request_level_sprites}): mark every sprite page this level needs into
     * the sprite-request set ({@code mark_sprite_request}). The two halves of the
     * packed {@code level_origin_id} are the origin tile pages; each exit's
     * {@code def_w} door sprite gets its highlight twin at {@code sprite - 8 + 185};
     * then every row of the six def tables ({@code def_e/def_p/def_h/def_r/def_u/def_c})
     * requests its packed {@code (lo, hi)} sprite/frame pair. The bytecode stages the
     * six tables through the static {@code a.c:[[[I} alias (rebuilt each call, carrying
     * no state); the canonical iterates a local array of the six owners instead.
     */
    public static void build_region_track() {
        GameCanvas.mark_sprite_request((short) (level_origin_id & 0xFFFF), 0);
        GameCanvas.mark_sprite_request((short) ((level_origin_id & 0xFFFF0000) >> 16), 0);
        for (int i = 0; i < GameCanvas.placement_exits.length; i++) {
            int sprite = GameCanvas.def_w[GameCanvas.placement_exits[i][4]][1];
            GameCanvas.mark_sprite_request(sprite, 0);
            GameCanvas.mark_sprite_request(sprite - 8 + 185, 0);
        }
        int[][][] tables = { GameCanvas.def_e, GameCanvas.def_p, GameCanvas.def_h,
                GameCanvas.def_r, GameCanvas.def_u, GameCanvas.def_c };
        for (int i = 0; i < tables.length; i++) {
            for (int j = 0; j < tables[i].length; j++) {
                short lo = (short) (tables[i][j][1] & 0xFFFF);
                short hi = (short) ((tables[i][j][1] & 0xFFFF0000) >> 16);
                GameCanvas.mark_sprite_request(lo, hi);
            }
        }
    }

    /**
     * {@code a.b:()V} — {@code build_door_stock}: give every chest/container door
     * (exit col-8 low byte 4 or 8) the next {@code container_contents} slot
     * (col 9 low) and sweep its tile's spatial-grid chain, collecting every
     * item-category entity into the container chain (hide, unlink when placed,
     * prepend), stamping the count into the slot's high half.
     */
    public static void build_door_stock() {
        if (GameCanvas.container_contents == null) {
            GameCanvas.container_contents = new int[tally_c];
            tally_c = 0;
        }
        for (int i = 0; i < GameCanvas.placement_exits.length; ++i) {
            byte kind = (byte) (GameCanvas.placement_exits[i][8] & 0xFF);
            if (kind != 4 && kind != 8) {
                continue;
            }
            int[] door = GameCanvas.placement_exits[i];
            door[9] = door[9] & 0xFFFF0000;
            int[] door2 = GameCanvas.placement_exits[i];
            door2[9] = door2[9] | (short) tally_c & 0xFFFF;
            short slot = (short) (GameCanvas.placement_exits[i][9] & 0xFFFF);
            GameCanvas.container_contents[slot] = GameCanvas.container_contents[slot] & 0xFFFF0000;
            GameCanvas.container_contents[slot] = GameCanvas.container_contents[slot] | 0xFFFF;
            ++tally_c;
            int walk =
                    entity_spatial_grid[
                            (short) ((GameCanvas.placement_exits[i][0] & 0xFFFF0000) >> 16)][
                            (short) (GameCanvas.placement_exits[i][0] & 0xFFFF)];
            int count = 0;
            while (walk != -1) {
                short next = (short) (entities[walk][1] & 0xFFFF);
                if ((entities[walk][3] & 0x100) != 0
                        || (entities[walk][3] & 0x200) != 0
                        || (entities[walk][3] & 0x40) != 0
                        || (entities[walk][3] & 0x80) != 0
                        || (entities[walk][3] & 0x400) != 0
                        || (entities[walk][3] & 0x2000) != 0) {
                    int[] taken = entities[walk];
                    taken[3] = taken[3] | 0x10000;
                    if ((entities[walk][3] & 2) != 0) {
                        unlink_entity(entities[walk]);
                    }
                    short at = (short) (GameCanvas.placement_exits[i][9] & 0xFFFF);
                    short head = (short) (GameCanvas.container_contents[at] & 0xFFFF);
                    int[] linked = entities[walk];
                    linked[1] = linked[1] & 0xFFFF0000;
                    int[] linked2 = entities[walk];
                    linked2[1] = linked2[1] | head & 0xFFFF;
                    GameCanvas.container_contents[at] =
                            GameCanvas.container_contents[at] & 0xFFFF0000;
                    GameCanvas.container_contents[at] =
                            GameCanvas.container_contents[at] | (short) walk & 0xFFFF;
                    ++count;
                }
                walk = next;
            }
            GameCanvas.container_contents[slot] = GameCanvas.container_contents[slot] & 0xFFFF;
            GameCanvas.container_contents[slot] =
                    GameCanvas.container_contents[slot] | (short) count << 16 & 0xFFFF0000;
        }
    }

    /**
     * {@code a.p:()V} — {@code build_container_stock}: allocate the one
     * {@code container_contents} table (sized by the placement tally, which then
     * restarts as the slot cursor) and give every merchant/chest creature (def
     * type 7/8) its four consecutive slots — a type 7 rolls category-0 (def_e
     * picks) and category-1 (def_p) stock, every 7/8 rolls the def_r
     * gold/consumable stock into fresh {@code placement_objects} rows, and a
     * type 8 rolls category-2 (def_h) stock.
     */
    public static void build_container_stock() {
        if (GameCanvas.container_contents == null) {
            GameCanvas.container_contents = new int[tally_c];
            tally_c = 0;
        }
        for (int i = 0; i < GameCanvas.npc_entities.length; ++i) {
            if (GameCanvas.npc_defs[GameCanvas.npc_entities[i][11]][27] != 7
                    && GameCanvas.npc_defs[GameCanvas.npc_entities[i][11]][27] != 8) {
                continue;
            }
            int[] holder = GameCanvas.npc_entities[i];
            holder[17] = holder[17] & 0xFFFF0000;
            int[] holder2 = GameCanvas.npc_entities[i];
            holder2[17] = holder2[17] | (short) tally_c & 0xFFFF;
            short slot = (short) (GameCanvas.npc_entities[i][17] & 0xFFFF);
            GameCanvas.container_contents[slot] = GameCanvas.container_contents[slot] & 0xFFFF0000;
            GameCanvas.container_contents[slot] = GameCanvas.container_contents[slot] | 0xFFFF;
            GameCanvas.container_contents[slot] = GameCanvas.container_contents[slot] & 0xFFFF;
            GameCanvas.container_contents[slot] = GameCanvas.container_contents[slot] | 0;
            ++tally_c;
            if (GameCanvas.npc_defs[GameCanvas.npc_entities[i][11]][27] == 7) {
                stock_roll(slot, GameCanvas.npc_defs[GameCanvas.npc_entities[i][11]][25], 0);
            }
            int slot_b = slot + 1;
            GameCanvas.container_contents[slot_b] =
                    GameCanvas.container_contents[slot_b] & 0xFFFF0000;
            GameCanvas.container_contents[slot_b] = GameCanvas.container_contents[slot_b] | 0xFFFF;
            GameCanvas.container_contents[slot_b] = GameCanvas.container_contents[slot_b] & 0xFFFF;
            GameCanvas.container_contents[slot_b] = GameCanvas.container_contents[slot_b] | 0;
            ++tally_c;
            if (GameCanvas.npc_defs[GameCanvas.npc_entities[i][11]][27] == 7) {
                stock_roll(slot_b, GameCanvas.npc_defs[GameCanvas.npc_entities[i][11]][25], 1);
            }
            int slot_c = slot_b + 1;
            GameCanvas.container_contents[slot_c] =
                    GameCanvas.container_contents[slot_c] & 0xFFFF0000;
            GameCanvas.container_contents[slot_c] = GameCanvas.container_contents[slot_c] | 0xFFFF;
            GameCanvas.container_contents[slot_c] = GameCanvas.container_contents[slot_c] & 0xFFFF;
            GameCanvas.container_contents[slot_c] = GameCanvas.container_contents[slot_c] | 0;
            ++tally_c;
            int from = 3;
            int to = GameCanvas.def_r.length - 1;
            if (GameCanvas.npc_defs[GameCanvas.npc_entities[i][11]][27] == 7) {
                from = 1;
                to = 2;
            }
            int expect = GameShell.random_in_range(5, 15);
            GameCanvas.container_contents[slot_c] = GameCanvas.container_contents[slot_c] & 0xFFFF;
            GameCanvas.container_contents[slot_c] =
                    GameCanvas.container_contents[slot_c] | (short) expect << 16 & 0xFFFF0000;
            for (int r = from; r <= to; ++r) {
                int free;
                if (GameCanvas.def_r[r][5] == 0
                        || GameCanvas.player_state[18] < GameCanvas.def_r[r][5]
                        || (free = GameCanvas.free_instance_row(GameCanvas.placement_objects)) < 0) {
                    continue;
                }
                short who = (short) (GameCanvas.placement_objects[free][2] & 0xFFFF);
                GameCanvas.placement_objects[free][4] = r;
                GameCanvas.placement_objects[free][6] =
                        GameCanvas.npc_defs[GameCanvas.npc_entities[i][11]][27] == 7
                                ? GameShell.random_in_range(100, 300)
                                : GameShell.random_in_range(5, 10);
                int[] taken = entities[who];
                taken[3] = taken[3] | 0x10000;
                if ((entities[who][3] & 2) != 0) {
                    unlink_entity(entities[who]);
                }
                short head = (short) (GameCanvas.container_contents[slot_c] & 0xFFFF);
                int[] linked = entities[who];
                linked[1] = linked[1] & 0xFFFF0000;
                int[] linked2 = entities[who];
                linked2[1] = linked2[1] | head & 0xFFFF;
                GameCanvas.container_contents[slot_c] =
                        GameCanvas.container_contents[slot_c] & 0xFFFF0000;
                GameCanvas.container_contents[slot_c] =
                        GameCanvas.container_contents[slot_c] | who & 0xFFFF;
            }
            int slot_d = slot_c + 1;
            GameCanvas.container_contents[slot_d] =
                    GameCanvas.container_contents[slot_d] & 0xFFFF0000;
            GameCanvas.container_contents[slot_d] = GameCanvas.container_contents[slot_d] | 0xFFFF;
            GameCanvas.container_contents[slot_d] = GameCanvas.container_contents[slot_d] & 0xFFFF;
            GameCanvas.container_contents[slot_d] = GameCanvas.container_contents[slot_d] | 0;
            ++tally_c;
            if (GameCanvas.npc_defs[GameCanvas.npc_entities[i][11]][27] == 8) {
                stock_roll(slot_d, GameCanvas.npc_defs[GameCanvas.npc_entities[i][11]][25], 2);
            }
        }
    }

    /**
     * The shared stock-roll section of {@code build_container_stock} (the original
     * inlines it three times; the canonical factors the identical body — the
     * crosswalk records the inline). Rolls 5..15 picks from the category table
     * into container slot {@code slot}: the def pick is uniform below the first
     * affix-flagged def row minus one, {@code chance} gates the generate roll,
     * each pick is def-applied, hidden, unlinked when placed, duplicate-merged
     * against the chain, else prepended.
     */
    private static void stock_roll(int slot, int chance, int category) {
        int[][] defs =
                category == 0 ? GameCanvas.def_e : category == 1 ? GameCanvas.def_p : GameCanvas.def_h;
        int[][] table =
                category == 0
                        ? GameCanvas.placement_category_0
                        : category == 1 ? GameCanvas.placement_category_1 : GameCanvas.placement_category_2;
        int bound = defs.length;
        for (int i = 0; i < defs.length; ++i) {
            if ((defs[i][3] & 1) != 0) {
                bound = i - 1;
                break;
            }
        }
        int expect = GameShell.random_in_range(5, 15);
        GameCanvas.container_contents[slot] = GameCanvas.container_contents[slot] & 0xFFFF;
        GameCanvas.container_contents[slot] =
                GameCanvas.container_contents[slot] | (short) expect << 16 & 0xFFFF0000;
        for (int i = 0; i < expect; ++i) {
            int free = GameCanvas.free_instance_row(table);
            if (free < 0) {
                continue;
            }
            int pick = GameShell.random_below(bound);
            boolean flagged = GameShell.random_below(100) < chance;
            short who = (short) (table[free][2] & 0xFFFF);
            apply_placement_category_def(pick, flagged, entities[who]);
            int[] taken = entities[who];
            taken[3] = taken[3] | 0x10000;
            if ((entities[who][3] & 2) != 0) {
                unlink_entity(entities[who]);
            }
            short head = (short) (GameCanvas.container_contents[slot] & 0xFFFF);
            boolean merged = false;
            for (short at = head; at != -1; at = (short) (entities[at][1] & 0xFFFF)) {
                if (entities[at][4] == entities[who][4]
                        && entities[at][6] == -1
                        && entities[at][7] == -1
                        && entities[who][6] == -1
                        && entities[who][7] == -1) {
                    entities[who][4] = -1;
                    merged = true;
                    break;
                }
            }
            if (merged) {
                continue;
            }
            int[] linked = entities[who];
            linked[1] = linked[1] & 0xFFFF0000;
            int[] linked2 = entities[who];
            linked2[1] = linked2[1] | head & 0xFFFF;
            GameCanvas.container_contents[slot] = GameCanvas.container_contents[slot] & 0xFFFF0000;
            GameCanvas.container_contents[slot] =
                    GameCanvas.container_contents[slot] | who & 0xFFFF;
        }
    }

    /**
     * {@code a.a:([I)V} — {@code link_entity}: push the row onto its tile's
     * spatial-grid chain (col-1 LOW threads the old head; the head becomes this
     * row's col-2 running index), set the 0x2 link bit, and stamp the occupancy.
     */
    public static void link_entity(int[] entity) {
        short tx = (short) (entity[0] & 0xFFFF);
        short ty = (short) ((entity[0] & 0xFFFF0000) >> 16);
        int old_head = entity_spatial_grid[ty][tx];
        entity[3] |= 2;
        entity[1] = entity[1] & 0xFFFF0000 | (short) old_head & 0xFFFF;
        entity_spatial_grid[ty][tx] = (short) (entity[2] & 0xFFFF);
        GameCanvas.register_in_occupancy_grid(entity, false);
    }

    /**
     * {@code a.b:([I)V} — {@code unlink_entity}: splice the row out of its tile
     * chain (identity walk), clear the 0x2 bit, poison its next-link low half
     * (0xFFFF), and re-stamp the occupancy with the cleared flavor.
     */
    public static void unlink_entity(int[] entity) {
        short tx = (short) (entity[0] & 0xFFFF);
        short ty = (short) ((entity[0] & 0xFFFF0000) >> 16);
        entity[3] &= -3;
        int prev = -1;
        int cursor = entity_spatial_grid[ty][tx];
        while (cursor != -1 && entities[cursor] != entity) {
            prev = cursor;
            cursor = (short) (entities[cursor][1] & 0xFFFF);
        }
        short next = (short) (entity[1] & 0xFFFF);
        if (prev != -1) {
            entities[prev][1] = entities[prev][1] & 0xFFFF0000 | next & 0xFFFF;
        } else {
            entity_spatial_grid[ty][tx] = next;
        }
        entity[1] = entity[1] & 0xFFFF0000 | 0xFFFF;
        GameCanvas.register_in_occupancy_grid(entity, true);
    }

    /**
     * {@code a.b:([I)I} — {@code combat_position}: a placed row's packed col-0
     * tile; a movable (0x8) row derives it from the reference point ({@code >> 12}
     * with the negative-axis floor).
     */
    public static int combat_position(int[] entity) {
        if ((entity[3] & 0x8) == 0) {
            return entity[0];
        }
        entity_point(entity, scratch_u);
        if (scratch_u[0] < 0) {
            scratch_u[0] = scratch_u[0] - 4096;
        }
        if (scratch_u[1] < 0) {
            scratch_u[1] = scratch_u[1] - 4096;
        }
        return (short) (scratch_u[0] >> 12) & 0xFFFF
                | (short) (scratch_u[1] >> 12) << 16 & 0xFFFF0000;
    }

    /**
     * {@code a.a:([III)V} — {@code place_entity} at a tile: unlink a linked row,
     * store the packed position, and re-link when the tile is in bounds.
     */
    public static void place_entity(int[] entity, int x, int y) {
        if ((entity[3] & 0x2) != 0) {
            unlink_entity(entity);
        }
        entity[0] = (short) x & 0xFFFF | (short) y << 16 & 0xFFFF0000;
        if (x < 0 || x >= tile_grid_width || y < 0 || y >= tile_grid_height) {
            return;
        }
        link_entity(entity);
    }

    /**
     * {@code a.b:()I} — {@code door_mask_read}: the current area's door-consumed
     * bitmask — {@code level_bitmask_n[player_state[11]]} for a real area, else
     * the area-less fallback slot {@code departed_level} ({@code a.d:I}).
     */
    public static int door_mask_read() {
        return GameCanvas.player_state[11] == -1
                ? departed_level
                : GameCanvas.level_bitmask_n[GameCanvas.player_state[11]];
    }

    /** {@code a.a:(I)V} — {@code door_mask_write}: the write side of {@code door_mask_read}. */
    public static void door_mask_write(int mask) {
        if (GameCanvas.player_state[11] == -1) {
            departed_level = mask;
        } else {
            GameCanvas.level_bitmask_n[GameCanvas.player_state[11]] = mask;
        }
    }

    /**
     * {@code a.a:()I} — {@code first_occupied_q_slot}: the first of the
     * interaction target's four {@code container_contents} slots whose HIGH
     * short (the stacked count) is positive, else -1. Consumed by the script
     * opcode 52 menu open and by the case-7 shop open (a live creature's
     * container list starts on its first stocked tab).
     */
    public static int first_occupied_q_slot() {
        int base = resolve_container_slot_base(GameCanvas.interaction_target_id, null);
        for (int i = 0; i < 4; ++i) {
            if ((short) ((GameCanvas.container_contents[base + i] & 0xFFFF0000) >> 16) > 0) {
                return i;
            }
        }
        return -1;
    }
}
