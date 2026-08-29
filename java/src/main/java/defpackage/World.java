package defpackage;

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
    public static int door_facing;

    /**
     * {@code a.s:I} — the map id currently loading (behavioral name mirrored
     * from the Rust owner; low confidence).
     */
    public static int loading_map;

    /** {@code a.a:Z} — whether the level build must (re)allocate the render grid. */
    public static boolean rebuild_tiles;

    /** {@code a.F:I} — the tile grid height. */
    public static int tile_grid_height;

    /** {@code a.r:I} — the tile grid width. */
    public static int tile_grid_width;

    /** {@code a.N:I} — the packed level-origin id; its high short picks the music zone. */
    public static int level_origin_id;

    /** {@code a.b:[[I} — the level tile map. */
    public static int[][] tile_map;

    /** {@code a.i:I} — the tile cell width (pixels). */
    public static int tile_cell_width;

    /** {@code a.p:I} — the tile cell height (pixels). */
    public static int tile_cell_height;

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
        GameCanvas.build_projectiles();
        LevelLoadTask.PROGRESS_PERCENT = 81;
        GameCanvas.build_spells();
        LevelLoadTask.PROGRESS_PERCENT = 84;
        GameCanvas.build_scripts();
        LevelLoadTask.PROGRESS_PERCENT = 86;
        GameCanvas.compute_conversation_region();
        LevelLoadTask.PROGRESS_PERCENT = 88;
        GameCanvas.snap_camera_to_player();
        LevelLoadTask.PROGRESS_PERCENT = 90;
        build_world_nav();
        LevelLoadTask.PROGRESS_PERCENT = 93;
        build_world_paths();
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
    public static int[][] entities;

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

    /** {@code a.q:()V} — {@code unload_world}: the world/canvas teardown. NOT YET RECOVERED. */
    public static void unload_world() {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.q:()V");
    }

    /**
     * {@code a.a:([IIII)I} — {@code move_entity}: the outer mover toward
     * fixed-point (x, y) under the flag mask; -2 clear, -1 blocked, else the
     * blocking entity index. NOT YET RECOVERED.
     */
    public static int move_entity(int[] entity, int x, int y, int mask) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.a:([IIII)I");
    }

    /** {@code a.d:()V} — cycle the menu-21 sub-slot back (behavioral name). NOT YET RECOVERED. */
    public static void cycle_menu_slot_back() {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.d:()V");
    }

    /** {@code a.g:()V} — cycle the menu-21 sub-slot forward (behavioral name). NOT YET RECOVERED. */
    public static void cycle_menu_slot_forward() {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.g:()V");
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

    /** {@code a.a:([I[I)V} — {@code entity_project}: project a row into {@code [x, y, z]}. NOT YET RECOVERED. */
    public static void entity_project(int[] entity, int[] out) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.a:([I[I)V");
    }

    /** {@code a.c:([I)I} — {@code entity_depth_key}. NOT YET RECOVERED. */
    public static int entity_depth_key(int[] entity) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.c:([I)I");
    }

    /** {@code a.f:()V} — {@code alloc_entity_spatial_grid}: every cell -1 (empty head). */
    public static void alloc_entity_spatial_grid() {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.f:()V");
    }

    /** {@code a.o:()V} — {@code build_entity_table}. */
    public static void build_entity_table() {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.o:()V");
    }

    /** {@code a.l:()V} — the region/level track builder (behavioral name, low). */
    public static void build_region_track() {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.l:()V");
    }

    /** {@code a.b:()V} — the world nav-graph builder (behavioral name, low). */
    public static void build_world_nav() {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.b:()V");
    }

    /** {@code a.p:()V} — the world path builder (behavioral name, low). */
    public static void build_world_paths() {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.p:()V");
    }

    /** {@code a.a:([I)V} — {@code link_entity}: link an entity row into the live world. */
    public static void link_entity(int[] entity) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.a:([I)V");
    }

    /** {@code a.b:([I)V} — {@code unlink_entity}. */
    public static void unlink_entity(int[] entity) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.b:([I)V");
    }

    /** {@code a.a:([III)V} — {@code place_entity} at a tile. */
    public static void place_entity(int[] entity, int x, int y) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.a:([III)V");
    }

    /** {@code a.b:()I} — {@code door_mask_read}: the current area's door-consumed mask. */
    public static int door_mask_read() {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.b:()I");
    }

    /** {@code a.a:(I)V} — {@code door_mask_write}. */
    public static void door_mask_write(int mask) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.a:(I)V");
    }

    /**
     * {@code a.a:()I} — the first index 0..3 whose {@code c.Q[base + i]} high
     * short is positive, else -1 (behavioral name, low confidence; consumed by
     * the script opcode 52 menu open).
     */
    public static int first_occupied_q_slot() {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.a:()I");
    }
}
