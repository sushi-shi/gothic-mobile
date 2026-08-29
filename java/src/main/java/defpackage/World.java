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

    /** {@code a.b:I} — the animated-tile page column (behavioral name, low). */
    public static int animated_page_column_b;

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

    /** {@code a.a:([I)Ljava/lang/String;} — {@code entity_display_name}. NOT YET RECOVERED. */
    public static String entity_display_name(int[] entity) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.a:([I)Ljava/lang/String;");
    }

    /** {@code a.a:([I)I} — {@code entity_value}: an item entity's gold value. NOT YET RECOVERED. */
    public static int entity_value(int[] entity) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.a:([I)I");
    }

    /**
     * {@code a.a:(I[I)I} — {@code resolve_container_slot_base}: the container
     * entity's base index into {@code GameCanvas.container_contents}. NOT YET RECOVERED.
     */
    public static int resolve_container_slot_base(int entity_index, int[] out) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.a:(I[I)I");
    }

    /** {@code a.a:([I[II)Z} — {@code reachable_within}: the grown-box overlap test. NOT YET RECOVERED. */
    public static boolean reachable_within(int[] attacker, int[] target, int range) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.a:([I[II)Z");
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

    /** {@code a.d:([I[I)V} — {@code entity_bbox}: the entity's world-space box into {@code out}. NOT YET RECOVERED. */
    public static void entity_bbox(int[] entity, int[] out) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.d:([I[I)V");
    }

    /** {@code a.b:([I[I)V} — {@code bbox_center}: the entity's box center into {@code out}. NOT YET RECOVERED. */
    public static void bbox_center(int[] entity, int[] out) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.b:([I[I)V");
    }

    /**
     * {@code a.a:([II)I} — {@code scan_entities}: the first entity whose box
     * overlaps {@code box} under the flag mask, or -1 (the walk continues via
     * the col-1 high-short link). NOT YET RECOVERED.
     */
    public static int scan_entities(int[] box, int mask) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.a:([II)I");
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

    /** {@code a.a:(III)Z} — {@code try_load_map}: the generated-map load attempt. NOT YET RECOVERED. */
    public static boolean try_load_map(int map, int x, int y) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.a:(III)Z");
    }

    /** {@code a.c:(III)V} — {@code load_map}: open + parse + build the map. NOT YET RECOVERED. */
    public static void load_map(int map, int x, int y) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.c:(III)V");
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
     * {@code a.c:[[I} — {@code model_page_counts}: the per-class page counts whose
     * double sum sizes the composed-model page arenas (the arena allocator).
     */
    public static int[][] model_page_counts = {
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

    /** {@code a.a:([I[I)V} — {@code entity_project}: project a row into {@code [x, y, z]}. NOT YET RECOVERED. */
    public static void entity_project(int[] entity, int[] out) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.a:([I[I)V");
    }

    /**
     * {@code a.b:([I[I)Z} — {@code has_clear_shot}: the ranged-attack clear-shot gate —
     * reference-point both entities, raycast between them (los mask 4144), and accept a
     * fully clear line or one whose first blocker is the target itself. NOT YET RECOVERED.
     */
    public static boolean has_clear_shot(int[] attacker, int[] target) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.b:([I[I)Z");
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

    /** {@code a.a:(IIIII[I)I} — {@code los_clear_default}: the non-scanning raycast forwarder. */
    public static int los_clear_default(int x0, int y0, int x1, int y1, int mask, int[] out) {
        return los_clear(x0, y0, x1, y1, mask, out, false);
    }

    /**
     * {@code a.a:(IIIII[IZ)I} — {@code los_clear}: the path-clearance raycast from
     * {@code (x0, y0)} to {@code (x1, y1)}: -2 clear, -1 tile-walled, else the blocking
     * entity index; {@code out} takes the hit point. NOT YET RECOVERED.
     */
    public static int los_clear(int x0, int y0, int x1, int y1, int mask, int[] out, boolean scan) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.a:(IIIII[IZ)I");
    }

    /** {@code a.c:([I)I} — {@code entity_depth_key}. NOT YET RECOVERED. */
    public static int entity_depth_key(int[] entity) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.c:([I)I");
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

    /** {@code a.a:(IZ[I)V} — {@code apply_placement_category_def}: seed a category row from its def. NOT YET RECOVERED. */
    public static void apply_placement_category_def(int id, boolean flagged, int[] row) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.a:(IZ[I)V");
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

    /** {@code a.l:()V} — the region/level track builder (behavioral name, low). */
    public static void build_region_track() {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.l:()V");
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

    /** {@code a.a:([I)V} — {@code link_entity}: link an entity row into the live world. */
    public static void link_entity(int[] entity) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.a:([I)V");
    }

    /** {@code a.b:([I)V} — {@code unlink_entity}. */
    public static void unlink_entity(int[] entity) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.b:([I)V");
    }

    /** {@code a.b:([I)I} — {@code combat_position}: the packed single-res position tile. NOT YET RECOVERED. */
    public static int combat_position(int[] entity) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.b:([I)I");
    }

    /** {@code a.a:([III)V} — {@code place_entity} at a tile. */
    public static void place_entity(int[] entity, int x, int y) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.a:([III)V");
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
