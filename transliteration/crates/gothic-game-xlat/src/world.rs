//! `a` (World) — the `"d"`-pack loader and the level tile/def tables.
//!
//! Implementation #1: strict transliteration. Provably the same program as the
//! recovered Java, NOT idiomatic Rust — do not refactor (docs/TRANSLITERATION.md).
//! Source: class `a` (jadx/cfr `a.java`), the resource-`"d"` reader driven by
//! `load_map` (`a.c:(III)V`) and `try_load_map` (`a.a:(III)Z`).
//!
//! ## `d`-pack and level-build coverage
//!
//! `read_pack_header` (`a.o:(DIS)V`) → the nine header definition parsers
//! (`read_entity_defs` = `a.i`, and `a.q/d/c/l/p/r/e/m`); then `read_map_section`
//! (`a.a:(I,DIS)[[I`) walks the map directory and reads the target map's tile
//! table via `read_int_table` (`a.a:(DIS,Z)[[I`) → `read_packed_int_table`
//! (`a.a:(DIS,I,[[I,Z)[[I`, the R8 per-operand-widening site). These two
//! implementations — this transliteration and the independent
//! [`gothic_formats::dpack`] parser — decode the SAME `"d"` blob; the oracle
//! (`tests/dpack_oracle.rs`) proves they agree (map count, section counts, tile
//! grids).
//!
//! ## Placement decode
//!
//! `read_placement_tables` (`a.b:(DIS)V`) sequences ten per-map sub-parsers over
//! the map body after the tile table: `read_placement_creatures`
//! (`a.f`, with its one helper `creature_init` = `c.c:(I)I`),
//! `read_placement_objects` (`a.g`), `read_placement_items` (`a.a:(DIS)V`),
//! `read_placement_markers` (`a.n`), `read_placement_triggers` (`a.k`), and
//! `read_placement_blobs` (`a.j`), the two category tables, and exits. The full
//! stream-order sequence is wired and byte-exact against the real `"d"` pack in
//! `tests/level_build.rs`. `build_entity_table`, `build_level`, the `load_map`
//! tail, procedural `try_load_map`, and `map_exists` are likewise represented,
//! including their spatial-grid and runtime-table builders.

use crate::game::{EntityRef, EntitySource, Game};
use crate::jio::ByteSource;
use crate::shell_random::{random_below, random_in_range};
use gothic_jvm::{ishl, ishr, java_div, java_rem, Clock, JavaError};

// The world boundary! macro retired batch 9 — the generator pair is ported.

const MASK_HI: i32 = 0xFFFF0000u32 as i32;

/// `(short)lo & 0xFFFF | (short)hi << 16 & 0xFFFF0000` — the recurring
/// short-pair pack used throughout the `d`-pack parsers. `lo`/`hi` are already-
/// widened `int`s holding a `byte`/`short` value; the pack keeps their low 16
/// bits in the low/high halves (R8: the `(short)` casts narrow, the mask selects).
#[inline]
fn pack_lo_hi(lo: i32, hi: i32) -> i32 {
    ((lo as i16 as i32) & 0xFFFF) | ((hi as i16 as i32).wrapping_shl(16) & MASK_HI)
}

/// `(short)(((byte)(word & 0xFF) << 12) / a.i)` — the scaled-coordinate cell used
/// by `read_entity_defs`/`read_def_w`: extract byte `shift..shift+8` of `word`,
/// narrow to a signed byte, shift up 12 and divide by the tile size.
#[inline]
fn scaled_coord(word: i32, shift: u32, tile_w: i32) -> Result<i32, JavaError> {
    let b = ((word.wrapping_shr(shift)) & 0xFF) as i8 as i32;
    java_div(b.wrapping_shl(12), tile_w).map(|v| v as i16 as i32)
}

// ===========================================================================
// read_pack_header — the nine global definition sections (a.o:(DIS)V)
// ===========================================================================

/// `a.o:(Ljava/io/DataInputStream;)V` — `read_pack_header`. Reads the nine global
/// definition sections back to back, in the fixed order the pack lays them out.
/// Each parser fills its `c.*` table the first time and `skip(len-2)`s a resident
/// one, so the header is consumed byte-exactly either way.
pub fn read_pack_header(g: &mut Game, dis: &mut ByteSource) -> Result<(), JavaError> {
    read_entity_defs(g, dis)?; // a.i -> c.a  (30 cols)
    read_def_r(g, dis)?; // a.q -> c.r  (7 cols)
    read_def_c(g, dis)?; // a.d -> c.c  (5 cols)
    read_def_e(g, dis)?; // a.c -> c.e  (17 cols)
    read_def_p(g, dis)?; // a.l -> c.p  (14 cols)
    read_def_w(g, dis)?; // a.p -> c.w  (6 cols)
    read_def_h(g, dis)?; // a.r -> c.h  (12 cols)
    read_def_u(g, dis)?; // a.e -> c.u  (11 cols)
    read_def_g(g, dis)?; // a.m -> c.g  (5 cols)
    Ok(())
}

// ===========================================================================
// The nine header section parsers.
// ===========================================================================

/// `a.i:(Ljava/io/DataInputStream;)V` — `read_entity_defs`. The 30-column
/// entity/item definition table `c.a` (`npc_defs`). Rows carry a packed id, a
/// scaled bounding box (divided by the tile size `a.i`), a class byte, and flags.
pub fn read_entity_defs(g: &mut Game, dis: &mut ByteSource) -> Result<(), JavaError> {
    let s = dis.read_short()?;
    let n = dis.read_short()? as i32;
    if g.canvas.npc_defs.is_empty() {
        g.canvas.npc_defs = vec![vec![0i32; 30]; n.max(0) as usize];
        for i in 0..n as usize {
            let tw = g.world.tile_w;
            let row = &mut g.canvas.npc_defs[i];
            row[13] = 0;
            row[0] = (dis.read_i8()? as i32).wrapping_shl(16) | (dis.read_short()? as i32);
            row[6] = dis.read_short()? as i32;
            row[12] = dis.read_short()? as i32;
            row[5] = dis.read_i8()? as i32;
            row[7] = dis.read_i8()? as i32;
            row[8] = dis.read_i8()? as i32;
            row[10] = dis.read_i8()? as i32;
            row[17] = dis.read_i8()? as i32;
            row[18] = dis.read_i8()? as i32;
            row[19] = dis.read_i8()? as i32;
            row[20] = dis.read_i8()? as i32;
            row[11] = dis.read_i8()? as i32;
            row[14] = dis.read_i8()? as i32;
            row[15] = dis.read_i8()? as i32;
            row[16] = dis.read_i8()? as i32;
            row[25] = dis.read_i8()? as i32;
            row[27] = dis.read_i8()? as i32;
            row[23] = dis.read_i8()? as i32;
            row[24] = dis.read_i8()? as i32;
            row[26] = dis.read_i8()? as i32;
            row[21] = dis.read_i8()? as i32;
            row[22] = dis.read_i8()? as i32;
            row[28] = dis.read_i8()? as i32;
            row[9] = java_div(4096, dis.read_i8()? as i32)?;
            row[29] = java_div((dis.read_i8()? as i32).wrapping_mul(4096), 10)?;
            row[13] |= 1i32.wrapping_shl(dis.read_i8()? as u32);
            let by = dis.read_i8()? as i32;
            if (by & 1) != 0 {
                row[13] |= 0x200;
            }
            if (by & 2) != 0 {
                row[13] |= 0x400;
            }
            if (by & 4) != 0 {
                row[13] |= 0x800;
            }
            if (by & 8) != 0 {
                row[13] |= 0x80;
            }
            let n2 = dis.read_int()?;
            row[2] = pack_lo_hi(scaled_coord(n2, 24, tw)?, scaled_coord(n2, 8, tw)?);
            row[3] = pack_lo_hi(scaled_coord(n2, 16, tw)?, scaled_coord(n2, 0, tw)?);
            row[1] = pack_lo_hi(dis.read_short()? as i32, dis.read_i8()? as i32);
            row[4] = -1;
            let by2 = dis.read_i8()? as i32;
            if by2 == 1 {
                row[4] &= 0xFFFFFF00u32 as i32;
                row[4] |= (dis.read_i8()? as i32) & 0xFF;
                row[4] &= 0xFFFF00FFu32 as i32;
                row[4] |= (dis.read_i8()? as i32).wrapping_shl(8) & 0xFF00;
                row[4] &= 0xFF00FFFFu32 as i32;
                row[4] |= (dis.read_i8()? as i32).wrapping_shl(16) & 0xFF0000;
            }
            if row[27] != 9 {
                continue;
            }
            // The `col27 == 9` clamp (all four sub-bytes of col 4 -> 0).
            row[4] &= 0xFFFFFF00u32 as i32;
            row[4] &= 0xFFFF00FFu32 as i32;
            row[4] &= 0xFF00FFFFu32 as i32;
            row[4] &= 0xFFFF;
        }
    } else {
        dis.skip((s as i32).wrapping_sub(2) as i64);
    }
    Ok(())
}

/// `a.q:(Ljava/io/DataInputStream;)V` — `read_def_r` -> `c.r` (7 columns).
pub fn read_def_r(g: &mut Game, dis: &mut ByteSource) -> Result<(), JavaError> {
    let s = dis.read_short()?;
    let n = dis.read_short()? as i32;
    if g.canvas.def_r.is_empty() {
        g.canvas.def_r = vec![vec![0i32; 7]; n.max(0) as usize];
        for i in 0..n as usize {
            let row = &mut g.canvas.def_r[i];
            row[0] = (dis.read_i8()? as i32).wrapping_shl(16) | (dis.read_short()? as i32);
            row[5] = dis.read_i8()? as i32;
            row[3] = dis.read_i8()? as i32;
            row[6] = dis.read_i8()? as i32;
            row[4] = dis.read_short()? as i32;
            row[1] &= MASK_HI;
            row[1] |= (dis.read_short()? as i32) & 0xFFFF;
            row[2] = dis.read_i8()? as i32;
        }
    } else {
        dis.skip((s as i32).wrapping_sub(2) as i64);
    }
    Ok(())
}

/// `a.d:(Ljava/io/DataInputStream;)V` — `read_def_c` -> `c.c` (5 columns).
pub fn read_def_c(g: &mut Game, dis: &mut ByteSource) -> Result<(), JavaError> {
    let s = dis.read_short()?;
    let n = dis.read_short()? as i32;
    if g.canvas.def_c.is_empty() {
        g.canvas.def_c = vec![vec![0i32; 5]; n.max(0) as usize];
        for i in 0..n as usize {
            let row = &mut g.canvas.def_c[i];
            row[0] = (dis.read_i8()? as i32).wrapping_shl(16) | (dis.read_short()? as i32);
            row[3] = (dis.read_i8()? as i32).wrapping_shl(16) | (dis.read_short()? as i32);
            row[4] = dis.read_i8()? as i32;
            row[1] &= MASK_HI;
            row[1] |= (dis.read_short()? as i32) & 0xFFFF;
            row[2] = dis.read_i8()? as i32;
        }
    } else {
        dis.skip((s as i32).wrapping_sub(2) as i64);
    }
    Ok(())
}

/// `a.c:(Ljava/io/DataInputStream;)V` — `read_def_e` -> `c.e` (17 columns, with a
/// variable-length affix list in columns 5..=9).
pub fn read_def_e(g: &mut Game, dis: &mut ByteSource) -> Result<(), JavaError> {
    let s = dis.read_short()?;
    let n = dis.read_short()? as i32;
    if g.canvas.def_e.is_empty() {
        g.canvas.def_e = vec![vec![0i32; 17]; n.max(0) as usize];
        for i in 0..n as usize {
            let row = &mut g.canvas.def_e[i];
            row[0] = (dis.read_i8()? as i32).wrapping_shl(16) | (dis.read_short()? as i32);
            row[15] = dis.read_i8()? as i32;
            row[11] = dis.read_i8()? as i32;
            row[10] = pack_lo_hi(dis.read_i8()? as i32, dis.read_i8()? as i32);
            row[13] = java_div((dis.read_i8()? as i32).wrapping_mul(4096), 10)?;
            row[12] = dis.read_i8()? as i32;
            row[4] = dis.read_short()? as i32;
            row[14] = dis.read_i8()? as i32;
            for k in 0..5 {
                row[5 + k] = -1;
            }
            let by = dis.read_i8()? as i32;
            if by >= 1 {
                row[3] |= 1;
                for j in 0..by as usize {
                    row[5 + j] = pack_lo_hi(dis.read_i8()? as i32, dis.read_i8()? as i32);
                }
            }
            row[1] &= MASK_HI;
            row[1] |= (dis.read_short()? as i32) & 0xFFFF;
            row[2] = dis.read_i8()? as i32;
            row[16] = dis.read_i8()? as i32;
        }
    } else {
        dis.skip((s as i32).wrapping_sub(2) as i64);
    }
    Ok(())
}

/// `a.l:(Ljava/io/DataInputStream;)V` — `read_def_p` -> `c.p` (14 columns, with a
/// variable-length affix list in columns 5..=9).
pub fn read_def_p(g: &mut Game, dis: &mut ByteSource) -> Result<(), JavaError> {
    let s = dis.read_short()?;
    let n = dis.read_short()? as i32;
    if g.canvas.def_p.is_empty() {
        g.canvas.def_p = vec![vec![0i32; 14]; n.max(0) as usize];
        for i in 0..n as usize {
            let row = &mut g.canvas.def_p[i];
            row[0] = (dis.read_i8()? as i32).wrapping_shl(16) | (dis.read_short()? as i32);
            row[10] = pack_lo_hi(dis.read_i8()? as i32, dis.read_i8()? as i32);
            row[11] = dis.read_i8()? as i32;
            row[12] = dis.read_i8()? as i32;
            row[13] = dis.read_i8()? as i32;
            row[4] = dis.read_short()? as i32;
            for k in 0..5 {
                row[5 + k] = -1;
            }
            let by = dis.read_i8()? as i32;
            if by >= 1 {
                row[3] |= 1;
                for j in 0..by as usize {
                    row[5 + j] = pack_lo_hi(dis.read_i8()? as i32, dis.read_i8()? as i32);
                }
            }
            row[1] &= MASK_HI;
            row[1] |= (dis.read_short()? as i32) & 0xFFFF;
            row[2] = dis.read_i8()? as i32;
        }
    } else {
        dis.skip((s as i32).wrapping_sub(2) as i64);
    }
    Ok(())
}

/// `a.p:(Ljava/io/DataInputStream;)V` — `read_def_w` -> `c.w` (6 columns; the
/// sprite/tile-graphic table, distinct from the `c.w` player record). Columns 2/3
/// are scaled by the tile size; the high bit of the type byte sets column 5.
pub fn read_def_w(g: &mut Game, dis: &mut ByteSource) -> Result<(), JavaError> {
    let s = dis.read_short()?;
    let n = dis.read_short()? as i32;
    if g.canvas.def_w.is_empty() {
        g.canvas.def_w = vec![vec![0i32; 6]; n.max(0) as usize];
        for i in 0..n as usize {
            let tw = g.world.tile_w;
            let row = &mut g.canvas.def_w[i];
            let n2 = dis.read_int()?;
            row[2] = pack_lo_hi(scaled_coord(n2, 24, tw)?, scaled_coord(n2, 8, tw)?);
            row[3] = pack_lo_hi(scaled_coord(n2, 16, tw)?, scaled_coord(n2, 0, tw)?);
            row[4] = java_div((dis.read_i8()? as i32).wrapping_shl(12), tw)?;
            let s2 = dis.read_short()? as i32;
            let mut by = dis.read_i8()? as i32;
            if (by & 0x80) == 128 {
                row[5] = 1;
                by = (by & 0x7F) as i8 as i32;
            }
            row[1] = pack_lo_hi(s2, by);
        }
    } else {
        dis.skip((s as i32).wrapping_sub(2) as i64);
    }
    Ok(())
}

/// `a.r:(Ljava/io/DataInputStream;)V` — `read_def_h` -> `c.h` (12 columns, with a
/// variable-length affix list in columns 5..=9).
pub fn read_def_h(g: &mut Game, dis: &mut ByteSource) -> Result<(), JavaError> {
    let s = dis.read_short()?;
    let n = dis.read_short()? as i32;
    if g.canvas.def_h.is_empty() {
        g.canvas.def_h = vec![vec![0i32; 12]; n.max(0) as usize];
        for i in 0..n as usize {
            let row = &mut g.canvas.def_h[i];
            row[0] = (dis.read_i8()? as i32).wrapping_shl(16) | (dis.read_short()? as i32);
            row[10] = dis.read_i8()? as i32;
            row[11] = dis.read_i8()? as i32;
            row[4] = dis.read_short()? as i32;
            for k in 0..5 {
                row[5 + k] = -1;
            }
            let by = dis.read_i8()? as i32;
            if by >= 1 {
                row[3] |= 1;
                for j in 0..by as usize {
                    row[5 + j] = pack_lo_hi(dis.read_i8()? as i32, dis.read_i8()? as i32);
                }
            }
            row[1] &= MASK_HI;
            row[1] |= (dis.read_short()? as i32) & 0xFFFF;
            row[2] = dis.read_i8()? as i32;
        }
    } else {
        dis.skip((s as i32).wrapping_sub(2) as i64);
    }
    Ok(())
}

/// `a.e:(Ljava/io/DataInputStream;)V` — `read_def_u` -> `c.u` (11 columns).
pub fn read_def_u(g: &mut Game, dis: &mut ByteSource) -> Result<(), JavaError> {
    let s = dis.read_short()?;
    let n = dis.read_short()? as i32;
    if g.canvas.def_u.is_empty() {
        g.canvas.def_u = vec![vec![0i32; 11]; n.max(0) as usize];
        for i in 0..n as usize {
            let row = &mut g.canvas.def_u[i];
            row[0] = (dis.read_i8()? as i32).wrapping_shl(16) | (dis.read_short()? as i32);
            row[10] = (dis.read_i8()? as i32).wrapping_shl(16) | (dis.read_short()? as i32);
            row[8] = dis.read_i8()? as i32;
            row[3] = dis.read_i8()? as i32;
            row[4] = dis.read_i8()? as i32;
            row[5] = dis.read_i8()? as i32;
            row[6] = pack_lo_hi(dis.read_i8()? as i32, dis.read_i8()? as i32);
            row[7] = dis.read_i8()? as i32;
            row[9] = dis.read_i8()? as i32;
            row[1] = pack_lo_hi(dis.read_short()? as i32, dis.read_i8()? as i32);
            row[2] = dis.read_i8()? as i32;
        }
    } else {
        dis.skip((s as i32).wrapping_sub(2) as i64);
    }
    Ok(())
}

/// `a.m:(Ljava/io/DataInputStream;)V` — `read_def_g` -> `c.g` (5 columns). Tallies
/// col-1==0 rows into `def_g_count_type0` (`c.t`) and col-1==1 into
/// `def_g_count_type1` (`c.ab`) — static-field increments, hence `iadd` not
/// `iinc` in the numeric shape.
pub fn read_def_g(g: &mut Game, dis: &mut ByteSource) -> Result<(), JavaError> {
    let s = dis.read_short()?;
    let n = dis.read_short()? as i32;
    if g.canvas.def_g.is_empty() {
        g.canvas.def_g = vec![vec![0i32; 5]; n.max(0) as usize];
        for i in 0..n as usize {
            {
                let row = &mut g.canvas.def_g[i];
                row[0] = (dis.read_i8()? as i32).wrapping_shl(16) | (dis.read_short()? as i32);
                row[1] = dis.read_i8()? as i32;
                row[3] = dis.read_i8()? as i32;
                row[2] = dis.read_i8()? as i32;
                row[4] = dis.read_i8()? as i32;
            }
            let col1 = g.canvas.def_g[i][1];
            if col1 == 0 {
                g.canvas.def_g_count_type0 = g.canvas.def_g_count_type0.wrapping_add(1);
                continue;
            }
            if col1 != 1 {
                continue;
            }
            g.canvas.def_g_count_type1 = g.canvas.def_g_count_type1.wrapping_add(1);
        }
    } else {
        dis.skip((s as i32).wrapping_sub(2) as i64);
    }
    Ok(())
}

// ===========================================================================
// Tile table — read_int_table (a.a:DIS,Z) -> read_packed_int_table (the R8 site)
// ===========================================================================

/// `a.a:(Ljava/io/DataInputStream;Z)[[I` — `read_int_table`. The tile-table
/// header `[i16 dim0][i16 dim1][u8 plane_count]`, then each plane merged into one
/// `dim1 × dim0` grid by [`read_packed_int_table`]. `bl` is set when this table is
/// a map tile table (it stamps the level-origin id `N` from the plane flags).
pub fn read_int_table(
    g: &mut Game,
    dis: &mut ByteSource,
    bl: bool,
) -> Result<Vec<Vec<i32>>, JavaError> {
    g.world.dim0 = dis.read_short()? as i32; // static r
    g.world.dim1 = dis.read_short()? as i32; // static F
    let n = dis.read_i8()? as i32; // plane_count (sign-extended; <0 => no planes)
    let mut grid: Option<Vec<Vec<i32>>> = None;
    let mut i = 0;
    while i < n {
        grid = Some(read_packed_int_table(g, dis, i, grid, bl)?);
        i += 1;
    }
    Ok(grid.unwrap_or_default())
}

/// `a.a:(Ljava/io/DataInputStream;I[[IZ)[[I` — `read_packed_int_table`. Decode one
/// plane and OR it into `grid` at a 16-bit word offset of `16*n` (plane 0 = low
/// word, plane 1 = high word). **R8 per-operand-widening site**: the cell value
/// `(by3 | by4<<8) << 16*n` and the mask `65535 << 16*n` widen the two `byte`s to
/// `int` first, and the shift count `16*n` is `wrapping_mul`/`wrapping_shl`
/// (numeric shape `[…, ishl, ior, imul, ishl, imul, ishl, iand, ior, …]`).
/// Encoding is a closed set: 0 = raw, 1 = RLE; any other value throws (R10).
pub fn read_packed_int_table(
    g: &mut Game,
    dis: &mut ByteSource,
    n: i32,
    grid: Option<Vec<Vec<i32>>>,
    bl: bool,
) -> Result<Vec<Vec<i32>>, JavaError> {
    let n2 = dis.read_short()? as i32; // width
    let n3 = dis.read_short()? as i32; // height
    let by = dis.read_i8()? as i32; // plane flag
    if g.canvas.player_state[11] == 0 {
        g.world.tile_w = 8;
        g.world.tile_h = 8;
    } else {
        g.world.tile_w = 16;
        g.world.tile_h = 16;
    }
    if bl {
        if n == 0 {
            g.world.level_origin &= MASK_HI;
            g.world.level_origin |= (by as i16 as i32) & 0xFFFF;
        } else {
            g.world.level_origin &= 0xFFFF;
            g.world.level_origin |= (by as i16 as i32).wrapping_shl(16) & MASK_HI;
        }
    }
    let shift = (16i32.wrapping_mul(n)) as u32;
    let mask = 65535i32.wrapping_shl(shift);

    let by2 = dis.read_i8()? as i32; // encoding
    let grid = match by2 {
        0 => {
            let mut grid =
                grid.unwrap_or_else(|| vec![vec![0i32; n2.max(0) as usize]; n3.max(0) as usize]);
            // Direct `grid[i2][n4]` indexing (an over-length later plane throws
            // ArrayIndexOutOfBounds, as in the original) — while loops, not `for`,
            // so the two-index mutable store stays borrow-checkable and faithful.
            let mut i2 = 0i32;
            while i2 < n3 {
                let mut n4 = 0usize;
                while (n4 as i32) < n2 {
                    let by3 = dis.read_i8()? as i32;
                    let by4 = dis.read_i8()? as i32;
                    let n5 = (by3 | by4.wrapping_shl(8)).wrapping_shl(shift);
                    grid[i2 as usize][n4] |= n5 & mask;
                    n4 += 1;
                }
                i2 += 1;
            }
            grid
        }
        1 => {
            let mut grid =
                grid.unwrap_or_else(|| vec![vec![0i32; n2.max(0) as usize]; n3.max(0) as usize]);
            let mut n7 = 0usize; // column
            let mut n8 = 0usize; // row
            while (n8 as i32) < n3 {
                let mut n10 = dis.read_i8()? as i32;
                if n10 < 0 {
                    // `while (++n10 <= 0)` — a run of (-n10) fill cells (0xFFFF).
                    loop {
                        n10 = n10.wrapping_add(1);
                        if n10 > 0 {
                            break;
                        }
                        let n9 = (-1i32).wrapping_shl(shift);
                        grid[n8][n7] |= n9 & mask;
                        n7 += 1;
                        if (n7 as i32) < n2 {
                            continue;
                        }
                        n7 = 0;
                        n8 += 1;
                    }
                    continue;
                }
                // `while (--n10 >= 0)` — `n10` literal 2-byte cells.
                loop {
                    n10 = n10.wrapping_sub(1);
                    if n10 < 0 {
                        break;
                    }
                    let n9v = dis.read_i8()? as i32;
                    let by5 = dis.read_i8()? as i32;
                    let n12 = (n9v | by5.wrapping_shl(8)).wrapping_shl(shift);
                    grid[n8][n7] |= n12 & mask;
                    n7 += 1;
                    if (n7 as i32) < n2 {
                        continue;
                    }
                    n7 = 0;
                    n8 += 1;
                }
            }
            grid
        }
        // The `switch default` throws `IOException` — the closed encoding set (R10).
        _ => return Err(JavaError::Io("IOException".to_string())),
    };
    Ok(grid)
}

// ===========================================================================
// read_map_section — walk the map directory to the target tile table (a.a:I,DIS)
// ===========================================================================

/// `a.a:(ILjava/io/DataInputStream;)[[I` — `read_map_section`. After
/// [`read_pack_header`] has consumed the nine header sections, this reads the map
/// directory `[i16 reserved][i16 map_count]`, allocates the per-level bitmask
/// tables (once), then skips section by section until the requested map `n`,
/// reads its tile table via [`read_int_table`], and returns it. Maps past the
/// directory return `None`.
///
/// The `read_placement_tables` (`a.b`) call after the tile table decodes the ten
/// per-map placement tables (D16 retired, increment 9); the method returns the
/// tile table on the next line, so the returned grid is unaffected while the
/// placement body is consumed to the section boundary.
pub fn read_map_section(
    g: &mut Game,
    n: i32,
    dis: &mut ByteSource,
) -> Result<Option<Vec<Vec<i32>>>, JavaError> {
    // The map-category selector (`a.b: I`) the placement parsers consume.
    g.world.map_category = 0;
    if n == 4 || n == 15 {
        g.world.map_category = 1;
    }
    if n == 5 || n == 16 {
        g.world.map_category = 0;
    }
    if n == 6 || n == 17 {
        g.world.map_category = 2;
    }
    if n == 7 || n == 18 {
        g.world.map_category = 3;
    }
    if n == 12 || n == 48 {
        g.world.map_category = 4;
    }
    if n == 3 || n == 24 {
        g.world.map_category = 0;
    }
    // Reset the placement tallies (populated by the a.b sub-parsers).
    g.world.tally_b = 0;
    g.world.tally_j = 0;
    g.world.tally_l = 0;
    g.world.tally_k = 0;
    g.world.tally_n = 0;
    g.world.tally_e = 0;
    g.world.tally_c = 0;

    dis.read_short()?; // reserved (read and discarded)
    let n2 = dis.read_short()? as i32; // map_count
    if g.canvas.level_bitmask_n.is_empty() {
        let len = n2.max(0) as usize;
        g.canvas.level_bitmask_n = vec![0i32; len];
        g.canvas.level_bitmask_o = vec![0i32; len];
        g.canvas.enemies_killed_mask = vec![0i32; len]; // c.s
        g.canvas.level_bitmask_k = vec![0i32; len];
        g.canvas.level_bitmask_t = vec![0i32; len];
        g.canvas.level_bitmask_m = vec![0i32; len];
        g.canvas.level_bitmask_j = vec![0i32; len];
        g.canvas.level_bitmask_p = vec![0i32; len];
    }
    for i in 0..n2 {
        let s = dis.read_short()? as i32; // section_len
        if i == n {
            let grid = read_int_table(g, dis, true)?;
            read_placement_tables(g, dis)?; // a.b — decode the placement body (D16 retired)
            return Ok(Some(grid));
        }
        dis.skip(s as i64);
    }
    Ok(None)
}

// ===========================================================================
// Placement sub-parsers — the ten callees `read_placement_tables` (a.b) drives
// over the map body after the tile table. Each fills one `c.*` runtime table.
// ===========================================================================

/// `c.a:([[I)V` (jadx `m55a`) — `clear_placement_table`. Resets each row's id
/// columns 0 and 4 to -1 across the whole table (the reserved-tail rows included),
/// the seed the object/item/marker/category parsers apply before writing rows.
pub(crate) fn clear_placement_table(table: &mut [Vec<i32>]) {
    for row in table.iter_mut() {
        row[4] = -1;
        row[0] = -1;
    }
}

/// `c.c:(I)I` (jadx `m84c`) — `creature_init`. Rolls a creature's initial derived
/// stat (col 19): 0 when the def lacks flag `0x800`, else a jittered value scaled
/// from the def's magnitude (col 12) — six seeded RNG draws (`HG.e`) plus a base.
/// Bumps `a.J` (`tally_j`) once. Divisors 5/20 are nonzero constants (plain `/`
/// matches Java integer division; no `i32::MIN / -1` case). R8 shape
/// `[iand,idiv,idiv,ishr,iadd,ishr,iadd,iadd,ishr,iadd,iadd,ishr,iadd,iadd,iadd]`.
pub(crate) fn creature_init(g: &mut Game, i2: usize) -> i32 {
    let d = g.canvas.npc_entities[i2][11] as usize; // def index
    if (g.canvas.npc_defs[d][13] & 0x800) == 0 {
        return 0;
    }
    let i4 = g.canvas.npc_defs[d][12] / 5;
    let i5 = if i4 > 2500 { 2500 } else { i4 };
    let i6 = i5 / 20;
    // Six RNG draws, left-to-right (each advances the shell RNG) — order pinned.
    let a1 = random_below(g, i6).wrapping_shr(2);
    let a2 = random_below(g, 2);
    let a3 = random_below(g, i6).wrapping_shr(2);
    let a4 = random_below(g, 2);
    let a5 = random_below(g, i6).wrapping_shr(2);
    let a6 = random_below(g, 2);
    let ie = a1
        .wrapping_add(a2)
        .wrapping_add(a3)
        .wrapping_add(a4)
        .wrapping_add(a5)
        .wrapping_add(a6);
    let i7 = i6.wrapping_shr(2).wrapping_add(2);
    g.world.tally_j = g.world.tally_j.wrapping_add(1); // a.J++
    i7.wrapping_add(ie)
}

/// `a.f:(Ljava/io/DataInputStream;)V` — `read_placement_creatures`. The richest
/// placement record: fills the 32-column runtime creature table `c.q`
/// (`npc_entities`) from a def index (col 11), a spawn tile (cols 4/5 = `byte *
/// 4096 + {2048,4095}`), the def's packed size (col 12), two AI/state indices
/// (cols 14/15), flag bits (col 13), two 2-slot quest/patrol operands (cols
/// 17/18, an opcode byte selecting a follow-up read — R10 closed switch), the
/// seeded initial stat via [`creature_init`] (col 19), and a trailing class byte
/// (col 27 low half). Bumps the tallies `a.B/J/l/K/n` and `f57c` (which size the
/// later object/item/category tables). Applies the persistent enemies-killed
/// bitmask `c.f125s` (`enemies_killed_mask`, indexed by the current map id
/// `c.w[11]`): a killed spawn is either respawn-cleared (col fixups) or hidden
/// (`0x10000`). Allocates the jagged aux table `c.f123b` (`creature_aux`).
pub fn read_placement_creatures(g: &mut Game, dis: &mut ByteSource) -> Result<(), JavaError> {
    let count = dis.read_i8()? as i32; // int i2 = readByte()
    let n = count.max(0) as usize;
    g.canvas.npc_entities = vec![vec![0i32; 32]; n];
    g.canvas.creature_aux = vec![Vec::new(); n]; // new int[count][] — jagged null rows
    let map = g.canvas.player_state[11];
    if map <= 2 {
        g.world.rebuild_tiles = false;
    }
    for i3 in 0..count as usize {
        g.canvas.npc_entities[i3][11] = dis.read_i8()? as i32;
        let d = g.canvas.npc_entities[i3][11] as usize;
        let i4 = g.canvas.npc_defs[d][27];
        if i4 != 9 && !(6..=8).contains(&i4) {
            g.world.rebuild_tiles = true;
        }
        let b2 = dis.read_i8()? as i32;
        let b3 = dis.read_i8()? as i32;
        g.canvas.npc_entities[i3][4] = b2.wrapping_mul(4096).wrapping_add(2048);
        g.canvas.npc_entities[i3][5] = b3.wrapping_mul(4096).wrapping_add(4095);
        let def6 = g.canvas.npc_defs[d][6];
        g.canvas.npc_entities[i3][12] = pack_lo_hi(def6, def6);
        g.canvas.npc_entities[i3][14] = dis.read_i8()? as i32;
        g.canvas.npc_entities[i3][15] = dis.read_i8()? as i32;
        let b4 = dis.read_i8()? as i32;
        if (b4 & 1) != 0 {
            g.canvas.npc_entities[i3][13] |= 1024;
        }
        if (b4 & 2) != 0 {
            g.canvas.npc_entities[i3][13] |= 2048;
        }
        if (b4 & 4) != 0 {
            g.canvas.npc_entities[i3][13] |= 4096;
        }
        let q14 = g.canvas.npc_entities[i3][14];
        let q15 = g.canvas.npc_entities[i3][15];
        let d23 = g.canvas.npc_defs[d][23];
        let d24 = g.canvas.npc_defs[d][24];
        let d26 = g.canvas.npc_defs[d][26];
        if q14 >= 0 || (d23 >= 0 && q14 != -2) {
            g.world.tally_b = g.world.tally_b.wrapping_add(1);
        }
        if q15 >= 0 || (d24 >= 0 && q15 != -2) {
            g.world.tally_b = g.world.tally_b.wrapping_add(1);
        }
        if d26 >= 0 {
            g.world.tally_l = g.world.tally_l.wrapping_add(1);
        }
        let mut i5 = if q14 >= 0 {
            g.canvas.def_e[q14 as usize][15]
        } else {
            -1
        };
        if q15 >= 0 && i5 != 2 && i5 != 3 {
            i5 = g.canvas.def_e[q15 as usize][15];
        }
        if d23 >= 0 && i5 != 2 && i5 != 3 {
            i5 = d23;
        }
        if d24 >= 0 && i5 != 2 && i5 != 3 {
            i5 = d24;
        }
        if i5 == 2 || i5 == 3 {
            g.world.tally_j = g.world.tally_j.wrapping_add(1);
        }
        let mut z2 = false;
        for i6 in 0..2usize {
            let b5 = dis.read_i8()? as i32;
            match b5 {
                2 => {
                    let hi = dis.read_i8()? as i32;
                    g.canvas.npc_entities[i3][17 + i6] = pack_lo_hi(b5, hi);
                    g.world.tally_j = g.world.tally_j.wrapping_add(1);
                }
                3 => {
                    let hi = dis.read_i8()? as i32;
                    g.canvas.npc_entities[i3][17 + i6] = pack_lo_hi(b5, hi);
                    g.world.tally_k = g.world.tally_k.wrapping_add(1);
                }
                5 => {
                    let hi = dis.read_i8()? as i32;
                    g.canvas.npc_entities[i3][17 + i6] = pack_lo_hi(b5, hi);
                    z2 = true;
                    g.world.tally_n = g.world.tally_n.wrapping_add(1);
                }
                // case 4 and the switch default both store -1.
                _ => {
                    g.canvas.npc_entities[i3][17 + i6] = -1;
                }
            }
            if g.canvas.npc_entities[i3][17 + i6] == -1 && g.canvas.npc_defs[d][21 + i6] != -1 {
                g.world.tally_j = g.world.tally_j.wrapping_add(1);
            }
        }
        let init = creature_init(g, i3);
        g.canvas.npc_entities[i3][19] = init;
        g.canvas.npc_entities[i3][21] = -1;
        if i4 == 7 || i4 == 8 {
            g.world.tally_b = g.world.tally_b.wrapping_add(25);
            g.world.tally_j = g.world.tally_j.wrapping_add(25);
            g.world.tally_l = g.world.tally_l.wrapping_add(25);
            g.world.tally_k = g.world.tally_k.wrapping_add(25);
            g.world.tally_c = g.world.tally_c.wrapping_add(4);
        } else {
            g.world.tally_c = g.world.tally_c.wrapping_add(1);
        }
        if (g.canvas.enemies_killed_mask[map as usize] & 1i32.wrapping_shl(i3 as u32)) != 0 {
            if z2 {
                g.canvas.npc_entities[i3][14] = -1;
                g.canvas.npc_entities[i3][15] = -1;
                g.canvas.npc_entities[i3][19] = 0;
                if ((g.canvas.npc_entities[i3][17] & 0xFFFF) as i16) != 5 {
                    g.canvas.npc_entities[i3][17] = -1;
                }
                if ((g.canvas.npc_entities[i3][18] & 0xFFFF) as i16) != 5 {
                    g.canvas.npc_entities[i3][18] = -1;
                }
                g.canvas.npc_entities[i3][12] &= MASK_HI;
                g.canvas.npc_entities[i3][12] |= 0xFFFF;
                g.canvas.enemies_killed_mask[map as usize] &= 1i32.wrapping_shl(i3 as u32) ^ -1;
            } else {
                g.canvas.npc_entities[i3][3] |= 0x10000;
                g.canvas.npc_entities[i3][0] = -1;
            }
        }
        g.canvas.npc_entities[i3][27] &= MASK_HI;
        g.canvas.npc_entities[i3][27] |= dis.read_i8()? as i32 & 0xFFFF;
        if map <= 2 && i4 == 9 {
            g.canvas.npc_entities[i3][3] |= 0x10000;
        }
    }
    Ok(())
}

/// `a.g:(Ljava/io/DataInputStream;)V` — `read_placement_objects`. Fills the
/// 7-column object table `c.f115l`, sized `count + tally_j + 15` (reserved tail).
/// Per row: an id byte (col 4), two packed byte-pairs (cols 0 and 5), a type byte
/// (col 6), and the "already-consumed" flag `0x10000` from the per-level bitmask
/// `c.O`. Reaches only the clear helper — no `c` sim.
pub fn read_placement_objects(g: &mut Game, dis: &mut ByteSource) -> Result<(), JavaError> {
    let count = dis.read_i8()? as i32; // byte b2
    let rows = count.wrapping_add(g.world.tally_j).wrapping_add(15);
    g.canvas.placement_objects = vec![vec![0i32; 7]; rows.max(0) as usize];
    clear_placement_table(&mut g.canvas.placement_objects);
    for i2 in 0..count as usize {
        g.canvas.placement_objects[i2][4] = dis.read_i8()? as i32;
        g.canvas.placement_objects[i2][0] =
            pack_lo_hi(dis.read_i8()? as i32, dis.read_i8()? as i32);
        g.canvas.placement_objects[i2][5] =
            pack_lo_hi(dis.read_i8()? as i32, dis.read_i8()? as i32);
        g.canvas.placement_objects[i2][6] = dis.read_i8()? as i32;
        let map = g.canvas.player_state[11];
        if map >= 0 && (g.canvas.level_bitmask_o[map as usize] & 1i32.wrapping_shl(i2 as u32)) != 0
        {
            g.canvas.placement_objects[i2][3] |= 0x10000;
        }
    }
    Ok(())
}

/// `a.a:(Ljava/io/DataInputStream;)V` — `read_placement_items`. Fills the 6-column
/// item table `c.f116d`, sized `count + tally_n`, and stamps the item count into
/// `a.j` (`placement_item_count`). Per row: id byte (col 4), two packed byte-pairs
/// (cols 0 and 5), and the `0x10000` flag from the per-level bitmask `c.K`.
pub fn read_placement_items(g: &mut Game, dis: &mut ByteSource) -> Result<(), JavaError> {
    let count = dis.read_i8()? as i32; // byte b2
    g.world.placement_item_count = count; // a.j = b2
    let rows = count.wrapping_add(g.world.tally_n);
    g.canvas.placement_items = vec![vec![0i32; 6]; rows.max(0) as usize];
    clear_placement_table(&mut g.canvas.placement_items);
    for i2 in 0..count as usize {
        g.canvas.placement_items[i2][4] = dis.read_i8()? as i32;
        g.canvas.placement_items[i2][0] = pack_lo_hi(dis.read_i8()? as i32, dis.read_i8()? as i32);
        g.canvas.placement_items[i2][5] = pack_lo_hi(dis.read_i8()? as i32, dis.read_i8()? as i32);
        let map = g.canvas.player_state[11];
        if map >= 0 && (g.canvas.level_bitmask_k[map as usize] & 1i32.wrapping_shl(i2 as u32)) != 0
        {
            g.canvas.placement_items[i2][3] |= 0x10000;
        }
    }
    Ok(())
}

/// `a.n:(Ljava/io/DataInputStream;)V` — `read_placement_markers`. Fills the
/// 6-column marker table `c.f122f`, sized exactly `count`. Per row: id byte
/// (col 4), two packed byte-pairs (cols 0 and 5), and the `0x10000` flag from the
/// per-level bitmask `c.f126p`.
pub fn read_placement_markers(g: &mut Game, dis: &mut ByteSource) -> Result<(), JavaError> {
    let count = dis.read_i8()? as i32; // int i2 = readByte()
    g.canvas.placement_markers = vec![vec![0i32; 6]; count.max(0) as usize];
    clear_placement_table(&mut g.canvas.placement_markers);
    for i3 in 0..count as usize {
        g.canvas.placement_markers[i3][4] = dis.read_i8()? as i32;
        g.canvas.placement_markers[i3][0] =
            pack_lo_hi(dis.read_i8()? as i32, dis.read_i8()? as i32);
        g.canvas.placement_markers[i3][5] =
            pack_lo_hi(dis.read_i8()? as i32, dis.read_i8()? as i32);
        let map = g.canvas.player_state[11];
        if map >= 0 && (g.canvas.level_bitmask_p[map as usize] & 1i32.wrapping_shl(i3 as u32)) != 0
        {
            g.canvas.placement_markers[i3][3] |= 0x10000;
        }
    }
    Ok(())
}

/// `a.k:(Ljava/io/DataInputStream;)V` — `read_placement_triggers`. Fills the
/// 7-column trigger table `c.f200t`: a `count` byte, then per row an opcode byte
/// (col 0) whose value selects a variable-width operand read (`switch` over
/// {3,11}/{4,9}/{8,13,18}/12/14, R10 closed — other opcodes read no operands),
/// col 1 stamped 1, and a trailing byte in col 6. Pure — no `c` sim reach.
pub fn read_placement_triggers(g: &mut Game, dis: &mut ByteSource) -> Result<(), JavaError> {
    let count = dis.read_i8()? as i32;
    g.canvas.trigger_table = vec![vec![0i32; 7]; count.max(0) as usize];
    for i3 in 0..count as usize {
        g.canvas.trigger_table[i3][0] = dis.read_i8()? as i32;
        g.canvas.trigger_table[i3][1] = 1;
        match g.canvas.trigger_table[i3][0] {
            3 | 11 => {
                g.canvas.trigger_table[i3][2] = dis.read_i8()? as i32;
                g.canvas.trigger_table[i3][3] = dis.read_short()? as i32;
            }
            4 | 9 => {
                g.canvas.trigger_table[i3][2] = dis.read_short()? as i32;
            }
            8 | 13 | 18 => {
                g.canvas.trigger_table[i3][2] = dis.read_i8()? as i32;
                g.canvas.trigger_table[i3][3] = dis.read_i8()? as i32;
                g.canvas.trigger_table[i3][4] = dis.read_i8()? as i32;
                g.canvas.trigger_table[i3][5] = dis.read_i8()? as i32;
            }
            12 => {
                g.canvas.trigger_table[i3][2] = dis.read_i8()? as i32;
                g.canvas.trigger_table[i3][3] = dis.read_short()? as i32;
                g.canvas.trigger_table[i3][4] = dis.read_i8()? as i32;
            }
            14 => {
                g.canvas.trigger_table[i3][2] = dis.read_short()? as i32;
                g.canvas.trigger_table[i3][3] = dis.read_i8()? as i32;
                g.canvas.trigger_table[i3][4] = dis.read_i8()? as i32;
            }
            _ => {}
        }
        g.canvas.trigger_table[i3][6] = dis.read_i8()? as i32;
    }
    Ok(())
}

/// `a.j:(Ljava/io/DataInputStream;)V` — `read_placement_blobs`. Fills the raw blob
/// list `c.f199b`: a `count` byte, then per row an `i16` length and that many
/// bytes read verbatim. Pure — no `c` sim reach.
pub fn read_placement_blobs(g: &mut Game, dis: &mut ByteSource) -> Result<(), JavaError> {
    let count = dis.read_i8()? as i32;
    g.canvas.placement_blobs = vec![Vec::new(); count.max(0) as usize];
    for i3 in 0..count as usize {
        let len = dis.read_short()? as i32;
        let len = len.max(0) as usize;
        let mut blob = vec![0i8; len];
        dis.read(&mut blob, 0, len);
        g.canvas.placement_blobs[i3] = blob;
    }
    Ok(())
}

/// `c.a:([I)[I` — `entity_descriptor`. Returns the definition-table row an
/// entity/placement record points at, selected by the first set def-flag bit in
/// `row[3]`. The def index is `row[4]` for every table except `npc_defs` (bit 32),
/// which is keyed by the creature def slot `row[11]`. `None` mirrors the Java
/// `null` when no def flag is set. Field homes resolved by descriptor + the
/// `read_def_*` write targets (R4): bit 32 `c.f112a` = `npc_defs`, 64 `c.f113e` =
/// `def_e`, 128 `c.f114p` = `def_p`, 256 `c.r` = `def_r`, 512 `c.f117c` = `def_c`,
/// 4096 `c.f119w` = `def_w`, 8192 `c.h` = `def_h`, 1024 `c.u` = `def_u`.
///
/// `pub(crate)`: the inventory item-name (`a.a:([I)String`) and the item-row
/// painter (`HG.a:(Graphics,String,Z,II)I`) resolve a slot's def row through this
/// same method (increment 31).
pub(crate) fn entity_descriptor<'a>(g: &'a Game, row: &[i32]) -> Option<&'a Vec<i32>> {
    let flags = row[3];
    if (flags & 32) != 0 {
        return Some(&g.canvas.npc_defs[row[11] as usize]);
    }
    if (flags & 64) != 0 {
        return Some(&g.canvas.def_e[row[4] as usize]);
    }
    if (flags & 128) != 0 {
        return Some(&g.canvas.def_p[row[4] as usize]);
    }
    if (flags & 256) != 0 {
        return Some(&g.canvas.def_r[row[4] as usize]);
    }
    if (flags & 512) != 0 {
        return Some(&g.canvas.def_c[row[4] as usize]);
    }
    if (flags & 4096) != 0 {
        return Some(&g.canvas.def_w[row[4] as usize]);
    }
    if (flags & 8192) != 0 {
        return Some(&g.canvas.def_h[row[4] as usize]);
    }
    if (flags & 1024) != 0 {
        return Some(&g.canvas.def_u[row[4] as usize]);
    }
    None
}

/// `a.a:([I)I` (jadx `a.m51a`) — `entity_value`. An item/entity record's value: the
/// base value in its def row (`entity_descriptor(item)[4]`) plus, for a MODIFIED
/// record (the `0x20000` affix flag in `item[3]`), a markup scaled by the affix
/// magnitudes packed in the low shorts of `item[6]`/`item[7]` (only the POSITIVE
/// halves contribute). The markup is `((base * 150) / 100) * (magSum >> 2)`. Reached
/// by the item-detail builder (`HG.f`) for the "value" line. R8: `wrapping_mul` and
/// [`java_div`] for the widen-before-op arithmetic; `magSum` is a sum of non-negative
/// shorts so `>> 2` is an arithmetic-safe floor. Shape `[iand, i2s, iadd, imul, idiv,
/// imul, ishr, iadd]`.
pub(crate) fn entity_value(g: &Game, item: &[i32]) -> i32 {
    // int i2 = c.a(iArr)[4];
    let mut i2 =
        entity_descriptor(g, item).expect("entity_value: item has no def row (Java NPE)")[4];
    // if ((iArr[3] & 131072) != 0) { ... }
    if (item[3] & 131072) != 0 {
        let mut i3 = 0i32;
        // if (iArr[6] > 0) i3 += (short)(iArr[6] & 65535);
        if item[6] > 0 {
            i3 = i3.wrapping_add((item[6] & 0xFFFF) as i16 as i32);
        }
        // if (iArr[7] > 0) i3 += (short)(iArr[7] & 65535);
        if item[7] > 0 {
            i3 = i3.wrapping_add((item[7] & 0xFFFF) as i16 as i32);
        }
        // i2 += ((i2 * 150) / 100) * (i3 >> 2);
        let markup = java_div(i2.wrapping_mul(150), 100)
            .unwrap()
            .wrapping_mul(ishr(i3, 2));
        i2 = i2.wrapping_add(markup);
    }
    i2
}

/// `a.b:([IIIII)I` — `combat_roll`. Draws one weighted `def_g` (`c.f120g`) entry
/// into `row[i5]` (packed `magnitude | row-index`) and returns the residual
/// budget `i2 - magnitude`. `i2` is a budget capped at 10 (early-out at ≤ 0);
/// candidates are the `def_g` rows whose col 1 == `i3` and whose col 4 has bit
/// `i4` set — one is chosen uniformly (`HG.b(1, count)`), its magnitude scaled by
/// `HG.b(1, cap) * col2`. Reads only `def_g` + the RNG. R8: `wrapping_mul` for the
/// magnitude, `pack_lo_hi` for the `(short)`-narrowed pack, `wrapping_sub` residual.
fn combat_roll(g: &mut Game, row: &mut [i32], i2: i32, i3: i32, i4: i32, i5: usize) -> i32 {
    let mut i6 = 0i32;
    let mut i7 = i2;
    if i2 > 10 {
        i7 = 10;
    } else if i7 <= 0 {
        return 0;
    }
    for i8 in 0..g.canvas.def_g.len() {
        if (g.canvas.def_g[i8][4] & 1i32.wrapping_shl(i4 as u32)) != 0
            && g.canvas.def_g[i8][1] == i3
        {
            i6 = i6.wrapping_add(1);
        }
    }
    if i6 <= 0 {
        return 0;
    }
    let target = random_in_range(g, 1, i6);
    let mut i9 = 0i32;
    for i10 in 0..g.canvas.def_g.len() {
        if (g.canvas.def_g[i10][4] & 1i32.wrapping_shl(i4 as u32)) != 0
            && g.canvas.def_g[i10][1] == i3
        {
            i9 = i9.wrapping_add(1);
            if i9 == target {
                let magnitude = random_in_range(g, 1, i7).wrapping_mul(g.canvas.def_g[i10][2]);
                row[i5] = pack_lo_hi(magnitude, i10 as i32);
                return i2.wrapping_sub(magnitude);
            }
        }
    }
    0
}

/// `a.c:([I)V` (jadx `m49c`) — `roll_placement_loot`. Rolls a category record's
/// two loot slots (cols 6 and 7) from the `def_g` pool via [`combat_roll`], then
/// flags the row generated (`|= 0x20000`). The loot budget seed is
/// `player_state[18]` floored at 5; the def-flag bit picks the pool index `i4`
/// (0/1/2 for the `def_e`/`def_p`/`def_h`-linked categories). A `HG.b(0, 100)`
/// roll chooses one slot, the other, or both (chaining the residual budget).
pub(crate) fn roll_placement_loot(g: &mut Game, row: &mut [i32]) {
    let seed = g.canvas.player_state[18];
    let budget = if seed < 5 { 5 } else { seed };
    let pool = if (row[3] & 64) != 0 {
        0
    } else if (row[3] & 128) != 0 {
        1
    } else if (row[3] & 8192) != 0 {
        2
    } else {
        0
    };
    let roll = random_in_range(g, 0, 100);
    if roll < 50 {
        combat_roll(g, row, budget, 1, pool, 6);
    } else if roll < 75 {
        combat_roll(g, row, budget, 0, pool, 7);
    } else {
        let residual = combat_roll(g, row, budget, 1, pool, 6);
        combat_roll(g, row, residual, 0, pool, 7);
    }
    row[3] |= 131072;
}

/// `a.a:(IZ[I)V` — `apply_placement_category_def`. The per-record tail of
/// [`read_placement_category`]: stamps the def id (col 4), clears the two loot
/// slots (cols 6/7), copies the linked def's col-10 datum into col 8 when the row
/// links a `def_e`/`def_p` table (flag bit 64/128, via [`entity_descriptor`]), and — when
/// the record's generate flag `z2` is set — rolls its loot ([`roll_placement_loot`]).
pub(crate) fn apply_placement_category_def(g: &mut Game, i2: i32, z2: bool, row: &mut [i32]) {
    row[4] = i2;
    row[6] = -1;
    row[7] = -1;
    if (row[3] & 64) != 0 || (row[3] & 128) != 0 {
        row[8] =
            entity_descriptor(g, row).expect("entity_descriptor: category flag bit 64/128 set")[10];
    }
    if z2 {
        roll_placement_loot(g, row);
    }
}

/// `a.a:(Ljava/io/DataInputStream;I)V` — `read_placement_category`. The generic
/// category-placement reader, run three times (`i2` = 0/1/2) over consecutive
/// stream segments to fill `c.i` / `c.n` / `c.f121y`. Allocates the table (`count`
/// rows + the sizing tally `tally_b`/`tally_l`/`tally_k` + 15 reserved runtime
/// rows), seeds it (`clear_placement_table`), then reads a FIXED 6-byte frame per
/// record — id byte (col 4), two packed byte-pairs (cols 0 and 5), and a
/// generate-flag byte (sets `0x20000`) — stamps the category flag bit
/// (`1 << {6,7,13}`), applies the def/loot tail ([`apply_placement_category_def`]),
/// and sets `0x10000` from the per-level bitmask (`c.t`/`c.M`/`c.J`). Each record
/// is detached (`mem::take`) while the def/loot helpers borrow `g`, then replaced.
pub fn read_placement_category(
    g: &mut Game,
    dis: &mut ByteSource,
    i2: i32,
) -> Result<(), JavaError> {
    let count = dis.read_i8()? as i32; // byte b2
    let (cols, cat_bit, rows) = match i2 {
        0 => (
            9usize,
            6u32,
            count.wrapping_add(g.world.tally_b).wrapping_add(15),
        ),
        1 => (
            9usize,
            7u32,
            count.wrapping_add(g.world.tally_l).wrapping_add(15),
        ),
        2 => (
            8usize,
            13u32,
            count.wrapping_add(g.world.tally_k).wrapping_add(15),
        ),
        _ => unreachable!("read_placement_category: i2 in {{0, 1, 2}}"),
    };
    let mut table = vec![vec![0i32; cols]; rows.max(0) as usize];
    clear_placement_table(&mut table);
    let map = g.canvas.player_state[11];
    // Faithful `for (i4 = 0; i4 < b2; i4++)`; i4 also drives the per-level bitmask
    // bit, so the index is load-bearing (not a plain row iteration).
    #[allow(clippy::needless_range_loop)]
    for i4 in 0..count as usize {
        let mut row = std::mem::take(&mut table[i4]);
        row[4] = dis.read_i8()? as i32;
        row[0] = pack_lo_hi(dis.read_i8()? as i32, dis.read_i8()? as i32);
        row[5] = pack_lo_hi(dis.read_i8()? as i32, dis.read_i8()? as i32);
        if dis.read_i8()? as i32 == 1 {
            row[3] |= 131072;
        }
        row[3] |= 1i32.wrapping_shl(cat_bit);
        apply_placement_category_def(g, row[4], (row[3] & 131072) != 0, &mut row);
        let bitmask = match i2 {
            0 => &g.canvas.level_bitmask_t,
            1 => &g.canvas.level_bitmask_m,
            _ => &g.canvas.level_bitmask_j,
        };
        if map >= 0 && (bitmask[map as usize] & 1i32.wrapping_shl(i4 as u32)) != 0 {
            row[3] |= 0x10000;
        }
        table[i4] = row;
    }
    match i2 {
        0 => g.canvas.placement_category_0 = table,
        1 => g.canvas.placement_category_1 = table,
        _ => g.canvas.placement_category_2 = table,
    }
    Ok(())
}

/// `c.h:(I)I` (jadx `m114h`) — `random_door_mask`. Accumulates `i2` independent
/// coin flips (`HG.e(2) == 1`) into a bitmask (`i2 <= 0` → 0). Pure — RNG only.
pub(crate) fn random_door_mask(g: &mut Game, i2: i32) -> i32 {
    let mut mask = 0i32;
    for i4 in 0..i2 {
        if random_below(g, 2) == 1 {
            mask |= 1i32.wrapping_shl(i4 as u32);
        }
    }
    mask
}

/// `a.h:(Ljava/io/DataInputStream;)V` — `read_placement_exits`. Fills the 11-col
/// exit/portal table `c.f118x`, sized exactly `count`. Each record is a FIXED
/// 9-byte frame: id (col 4), four tile bytes `b2..b5`, cols 6/7, a type byte `b6`,
/// and the high byte of col 8. A closed `b6` switch then derives runtime state
/// WITHOUT consuming more stream — `b6 <= 0` seeds an animation phase from the
/// sprite frame count (`sprite_meta[def_w[id][1]*11+5]`) via `HG.e` + `c.m98a`
/// (`row[10] |= 0x30000`); `b6 == 4/5` packs a random door mask
/// ([`random_door_mask`]) and a per-map instance id (`tally_e`, stepped by 2), and
/// `b6 == 5` under the level bitmask sets `world_flag_n`; `b6 == 8` just bumps
/// `tally_c`. The tile coordinates come from `b2..b5` scaled by the tile size
/// `a.i` (`tile_w`). R8: each `byte << 12` widens, `java_div` by `tile_w`,
/// `java_rem` by 4096, `pack_lo_hi` narrows via `(short)`.
pub fn read_placement_exits(g: &mut Game, dis: &mut ByteSource) -> Result<(), JavaError> {
    let count = dis.read_i8()? as i32; // int i2 = readByte()
    g.canvas.placement_exits = vec![vec![0i32; 11]; count.max(0) as usize];
    for i3 in 0..count as usize {
        g.canvas.placement_exits[i3][4] = dis.read_i8()? as i32;
        let b2 = dis.read_i8()? as i32;
        let b3 = dis.read_i8()? as i32;
        let b4 = dis.read_i8()? as i32;
        let b5 = dis.read_i8()? as i32;
        g.canvas.placement_exits[i3][6] = dis.read_i8()? as i32;
        g.canvas.placement_exits[i3][7] = dis.read_i8()? as i32;
        let b6 = dis.read_i8()? as i32;
        let hi8 = dis.read_i8()? as i32;
        g.canvas.placement_exits[i3][8] = pack_lo_hi(b6, hi8);
        if b6 <= 0 {
            let def_id = g.canvas.placement_exits[i3][4] as usize;
            let w1 = g.canvas.def_w[def_id][1];
            let s2 = g.canvas.sprite_meta[w1.wrapping_mul(11).wrapping_add(5) as usize] as i32;
            if s2 > 1 {
                g.canvas.placement_exits[i3][10] &= MASK_HI;
                let phase = random_below(g, s2); // (short) HG.e(s2)
                g.canvas.placement_exits[i3][10] |= (phase as i16 as i32) & 0xFFFF;
                // c.m98a(row, true): row[10] |= 0x10000, then (z2) row[10] |= 0x20000.
                g.canvas.placement_exits[i3][10] |= 0x10000;
                g.canvas.placement_exits[i3][10] |= 0x20000;
            }
        } else if b6 == 4 || b6 == 5 {
            let e = g.world.tally_e; // a.E, unchanged until the `E += 2` at the branch end
            let i4 = g.canvas.placement_exits[i3][6];
            g.canvas.placement_exits[i3][8] &= 0x00FF_FFFF;
            g.canvas.placement_exits[i3][8] |=
                (i4 as i8 as i32).wrapping_shl(24) & (0xFF00_0000u32 as i32);
            g.canvas.placement_exits[i3][6] = 0;
            g.world.tally_c = g.world.tally_c.wrapping_add(1); // f57c++
            let door_mask = random_door_mask(g, i4);
            g.canvas.placement_exits[i3][9] &= 0xFFFF;
            g.canvas.placement_exits[i3][9] |= (door_mask as i16 as i32).wrapping_shl(16) & MASK_HI;
            let map = g.canvas.player_state[11];
            if map >= 0
                && (g.canvas.level_bitmask_n[map as usize] & 1i32.wrapping_shl(e as u32)) != 0
            {
                let def_id = g.canvas.placement_exits[i3][4] as usize;
                let w1 = g.canvas.def_w[def_id][1];
                let i5 =
                    g.canvas.sprite_meta[w1.wrapping_mul(11).wrapping_add(5) as usize] as i32 - 1;
                g.canvas.placement_exits[i3][10] &= MASK_HI;
                g.canvas.placement_exits[i3][10] |= (i5 as i16 as i32) & 0xFFFF;
                if b6 == 5 {
                    g.canvas.placement_exits[i3][3] |= 0x8000;
                    g.canvas.world_flag_n = true;
                }
            }
            g.canvas.placement_exits[i3][8] &= 0xFFFF_00FFu32 as i32; // & (-65281)
            g.canvas.placement_exits[i3][8] |= (e as i8 as i32).wrapping_shl(8) & 0xFF00;
            g.world.tally_e = e.wrapping_add(2); // E += 2
        } else if b6 == 8 {
            g.world.tally_c = g.world.tally_c.wrapping_add(1); // f57c++
        }
        g.canvas.placement_exits[i3][10] &= 0x00FF_FFFF;
        g.canvas.placement_exits[i3][10] |= 0x0100_0000;
        let tile_w = g.world.tile_w;
        let i6 = b2
            .wrapping_shl(12)
            .wrapping_add(java_div(b4.wrapping_shl(12), tile_w)?)
            .wrapping_add(2048);
        let i7 = b3
            .wrapping_shl(12)
            .wrapping_sub(java_div(b5.wrapping_shl(12), tile_w)?)
            .wrapping_add(4096)
            .wrapping_add(g.canvas.placement_exits[i3][6].wrapping_mul(4096))
            .wrapping_sub(1);
        g.canvas.placement_exits[i3][0] = pack_lo_hi(i6 >> 12, i7 >> 12);
        g.canvas.placement_exits[i3][5] = pack_lo_hi(java_rem(i6, 4096)?, java_rem(i7, 4096)?);
        let def_id = g.canvas.placement_exits[i3][4] as usize;
        if g.canvas.def_w[def_id][2] == g.canvas.def_w[def_id][3] {
            g.canvas.placement_exits[i3][3] |= 0x8000;
        }
    }
    Ok(())
}

/// `a.b:(Ljava/io/DataInputStream;)V` — `read_placement_tables`. Runs the ten
/// per-map placement sub-parsers over the map body after the tile table, in the
/// fixed stream order `f, g, a(DIS), a(DIS,0), a(DIS,1), h, a(DIS,2), n, k, j`:
/// creatures, objects, items, category 0, category 1, exits, category 2, markers,
/// triggers, blobs. Consumes the ENTIRE placement body to the section boundary —
/// **D16 retired** in increment 9 by landing the last two interleaved parsers
/// (`read_placement_category` and `read_placement_exits`). [`read_map_section`]
/// returns its tile table on the line immediately after; the whole-body byte-exact
/// consumption is proven by `tests/level_build.rs`.
pub fn read_placement_tables(g: &mut Game, dis: &mut ByteSource) -> Result<(), JavaError> {
    read_placement_creatures(g, dis)?; // a.f
    read_placement_objects(g, dis)?; // a.g
    read_placement_items(g, dis)?; // a.a:(DIS)
    read_placement_category(g, dis, 0)?; // a.a:(DIS,0)
    read_placement_category(g, dis, 1)?; // a.a:(DIS,1)
    read_placement_exits(g, dis)?; // a.h
    read_placement_category(g, dis, 2)?; // a.a:(DIS,2)
    read_placement_markers(g, dis)?; // a.n
    read_placement_triggers(g, dis)?; // a.k
    read_placement_blobs(g, dis)?; // a.j
    Ok(())
}

// ===========================================================================
// Recorded boundaries into the `c` simulation / procedural generator (D17).
// ===========================================================================

/// Resolve an [`EntityRef`] in the master table `a.d` to its owning row (R4 — the
/// placement/level table is the one owner; `a.d` is the reference view).
pub(crate) fn entity_row(g: &Game, r: EntityRef) -> &Vec<i32> {
    match r.src {
        EntitySource::Player => &g.canvas.player_state,
        EntitySource::Npc => &g.canvas.npc_entities[r.row],
        EntitySource::Exit => &g.canvas.placement_exits[r.row],
        EntitySource::Cat0 => &g.canvas.placement_category_0[r.row],
        EntitySource::Cat1 => &g.canvas.placement_category_1[r.row],
        EntitySource::Object => &g.canvas.placement_objects[r.row],
        EntitySource::Item => &g.canvas.placement_items[r.row],
        EntitySource::Cat2 => &g.canvas.placement_category_2[r.row],
        EntitySource::Marker => &g.canvas.placement_markers[r.row],
        EntitySource::TableJ => &g.canvas.table_j[r.row],
        EntitySource::TableO => &g.canvas.table_o[r.row],
        EntitySource::TableV => &g.canvas.table_v[r.row],
    }
}

/// Mutable [`entity_row`]. Stamps through `a.d` mutate the one owning table row.
pub(crate) fn entity_row_mut(g: &mut Game, r: EntityRef) -> &mut Vec<i32> {
    match r.src {
        EntitySource::Player => &mut g.canvas.player_state,
        EntitySource::Npc => &mut g.canvas.npc_entities[r.row],
        EntitySource::Exit => &mut g.canvas.placement_exits[r.row],
        EntitySource::Cat0 => &mut g.canvas.placement_category_0[r.row],
        EntitySource::Cat1 => &mut g.canvas.placement_category_1[r.row],
        EntitySource::Object => &mut g.canvas.placement_objects[r.row],
        EntitySource::Item => &mut g.canvas.placement_items[r.row],
        EntitySource::Cat2 => &mut g.canvas.placement_category_2[r.row],
        EntitySource::Marker => &mut g.canvas.placement_markers[r.row],
        EntitySource::TableJ => &mut g.canvas.table_j[r.row],
        EntitySource::TableO => &mut g.canvas.table_o[r.row],
        EntitySource::TableV => &mut g.canvas.table_v[r.row],
    }
}

/// One `build_entity_table` copy loop: append `len` rows of `src` to `d`, stamping
/// each row's col 2 = `pack_lo_hi(running_index, source_row)`, col 1 = -1, and the
/// per-source `flags` into col 3. The Java clear-low/set-low/clear-high/set-high
/// col-2 sequence overwrites the field wholesale, so it nets to the `pack_lo_hi`.
fn append_entity_rows(
    g: &mut Game,
    d: &mut Vec<EntityRef>,
    run: &mut i32,
    src: EntitySource,
    len: usize,
    flags: &[i32],
) {
    for row in 0..len {
        let er = EntityRef { src, row };
        d.push(er);
        let i2 = *run;
        let cell = entity_row_mut(g, er);
        cell[2] = pack_lo_hi(i2, row as i32);
        cell[1] = -1;
        for &f in flags {
            cell[3] |= f;
        }
        *run = run.wrapping_add(1);
    }
}

/// `a.o:()V` — `build_entity_table`. Assembles the master entity table `a.d` from
/// the player record (`c.w`) plus the eight decoded placement tables and the three
/// level-build tables (`c.j`/`c.o`/`c.f244v`, empty on the New-Game path — their
/// builders are boundaries), appending each row by reference (R4) and stamping the
/// running/source index (col 2), the reset link (col 1 = -1) and the per-source
/// category flag bits (col 3). Then registers every entity NOT flagged `0x10000`
/// (i.e. everything except the `c.j`/`c.o` rows) into the spatial grids via the
/// combat-position helper (`a.b`) and the placement helper (`a.a:([III)V`). The
/// entity spatial grid `f59a` must be allocated first (`alloc_entity_spatial_grid`,
/// the `a.f()` build_level calls before this); the `c.S` occupancy grid is
/// optional (`register_in_occupancy_grid` early-returns while it is unallocated).
pub fn build_entity_table(g: &mut Game) {
    // a.d = new int[1 + Σ table lengths][]; modeled as the ordered reference list.
    let mut d: Vec<EntityRef> = Vec::new();

    // d[0] = c.w (the player). Stamp col 2 = 0 (pack_lo_hi(0,0)), col 1 = -1,
    // col 3 = 16 | 4 | 8.
    d.push(EntityRef {
        src: EntitySource::Player,
        row: 0,
    });
    {
        let w = &mut g.canvas.player_state;
        w[2] = pack_lo_hi(0, 0);
        w[1] = -1;
        w[3] = 0;
        w[3] |= 16;
        w[3] |= 4;
        w[3] |= 8;
    }

    // The eleven copy loops, in the fixed a.o order. `run` is the running index
    // (starts at 1, after the player); the per-source flag bits are literal.
    let mut run = 1i32;
    let n = g.canvas.npc_entities.len();
    append_entity_rows(g, &mut d, &mut run, EntitySource::Npc, n, &[32, 8, 4]);
    let n = g.canvas.placement_exits.len();
    append_entity_rows(g, &mut d, &mut run, EntitySource::Exit, n, &[4096]);
    let n = g.canvas.placement_category_0.len();
    append_entity_rows(g, &mut d, &mut run, EntitySource::Cat0, n, &[64]);
    let n = g.canvas.placement_category_1.len();
    append_entity_rows(g, &mut d, &mut run, EntitySource::Cat1, n, &[128]);
    let n = g.canvas.placement_objects.len();
    append_entity_rows(g, &mut d, &mut run, EntitySource::Object, n, &[256]);
    let n = g.canvas.placement_items.len();
    append_entity_rows(g, &mut d, &mut run, EntitySource::Item, n, &[512]);
    let n = g.canvas.placement_category_2.len();
    append_entity_rows(g, &mut d, &mut run, EntitySource::Cat2, n, &[8192]);
    let n = g.canvas.placement_markers.len();
    append_entity_rows(g, &mut d, &mut run, EntitySource::Marker, n, &[1024]);
    let n = g.canvas.table_j.len();
    append_entity_rows(
        g,
        &mut d,
        &mut run,
        EntitySource::TableJ,
        n,
        &[2048, 8, 65536],
    );
    let n = g.canvas.table_o.len();
    append_entity_rows(
        g,
        &mut d,
        &mut run,
        EntitySource::TableO,
        n,
        &[262144, 8, 32768, 65536],
    );
    let n = g.canvas.table_v.len();
    append_entity_rows(g, &mut d, &mut run, EntitySource::TableV, n, &[16384, 8]);

    g.world.entities = d;

    // for (i14 = 0; i14 < i2; i14++) if ((d[i14][3] & 0x10000) == 0) { … register }
    for i14 in 0..g.world.entities.len() {
        let er = g.world.entities[i14];
        if entity_row(g, er)[3] & 65536 == 0 {
            let ib = combat_position(g, er);
            let i2 = (ib & 0xFFFF) as i16 as i32;
            let i3 = ((ib & MASK_HI) >> 16) as i16 as i32;
            place_entity(g, er, i2, i3);
        }
    }
}

/// `a.b:([I)I` — the tile-cell position of an entity, packed `lo|hi<<16`. Rows
/// without the movable flag (`0x8`) use their stored packed position (col 0)
/// directly; movable rows resolve a fixed-point centre via [`entity_point`], floor
/// negatives to the next lower cell, then shift `>> 12` into tile units.
fn combat_position(g: &Game, er: EntityRef) -> i32 {
    let row = entity_row(g, er);
    if row[3] & 8 == 0 {
        return row[0];
    }
    let p = entity_point(row);
    let mut u0 = p[0];
    let mut u1 = p[1];
    if u0 < 0 {
        u0 = u0.wrapping_sub(4096);
    }
    if u1 < 0 {
        u1 = u1.wrapping_sub(4096);
    }
    pack_lo_hi(u0 >> 12, u1 >> 12)
}

/// `a.c:([I[I)V` — an entity's fixed-point reference point `(x, y)`. Blob rows
/// (`0x800`) use the bbox midpoint (cols 4/6, 5/7); movable rows (`0x8`) use their
/// stored anchor (cols 4/5); the rest project the packed tile position (col 0)
/// into fixed point, offset by the sprite anchor (cols 5, `0x1000` rows) or the
/// half-cell centre (2048).
pub fn entity_point(row: &[i32]) -> [i32; 2] {
    if row[3] & 2048 != 0 {
        return [
            row[4].wrapping_add(row[6]) >> 1,
            row[5].wrapping_add(row[7]) >> 1,
        ];
    }
    if row[3] & 8 != 0 {
        return [row[4], row[5]];
    }
    let mut x = ((row[0] & 0xFFFF) as i16 as i32).wrapping_shl(12);
    let mut y = (((row[0] & MASK_HI) >> 16) as i16 as i32).wrapping_shl(12);
    if row[3] & 4096 != 0 {
        x = x.wrapping_add((row[5] & 0xFFFF) as i16 as i32);
        y = y.wrapping_add(((row[5] & MASK_HI) >> 16) as i16 as i32);
    } else {
        x = x.wrapping_add(2048);
        y = y.wrapping_add(2048);
    }
    [x, y]
}

/// `a.b:([I[I)Z` — `has_clear_shot`: the ranged-attack clear-shot gate. Reference-point
/// both entities ([`entity_point`] = `a.c`, the Java scratch vectors `a.n`/`a.g` are
/// locals here, D6), raycast between them with the los mask `4144`
/// (`0x1000 | 0x20 | 0x10`, per-entity scan on), and accept a fully clear line (`-2`)
/// or one whose FIRST blocker is the target itself (the returned blocker id equals the
/// target's `col2` low short). Consumed by [`crate::npc::attack_decision`]'s
/// weapon-class 2/3 (ranged) arm.
pub(crate) fn has_clear_shot(g: &mut Game, a_row: &[i32], b_row: &[i32]) -> bool {
    let n = entity_point(a_row); // a.c(nArray, a.n)
    let gv = entity_point(b_row); // a.c(nArray2, a.g)
    let mut c = [0i32; 2]; // a.c (the los out scratch)
    let r = los_clear(g, n[0], n[1], gv[0], gv[1], 4144, &mut c, true);
    let s = (b_row[2] & 0xFFFF) as i16 as i32;
    r == -2 || r == s
}

/// `c.a:(I[I)Z` — the target-eligibility test the AI runs as `a(i6, a.d[link])`
/// (jadx `a(int, int[])`): may creature `i2` (a row of `npc_entities`) engage the
/// candidate `target` row? A candidate flagged the player (`col3 & 16`) is engageable
/// when the creature has no active combat target (`col13 & 128 == 0`) and the player
/// is alive (`(short) w[12] > 0`); a candidate flagged a creature (`col3 & 32`) that
/// is neither passive (`col13 & 2`) nor culled (`col3 & 0x10000`) is engageable when
/// either side lacks the combat-target flag. Anything else is not a target.
///
/// Reads only `npc_entities[i2]` (the aggressor) and the `target` row plus the player
/// record `player_state` (`c.w`); no mutation. R8: all `int`, the HP is the low signed
/// short of the player's col 12.
pub(crate) fn can_target(g: &Game, i2: usize, target: &[i32]) -> bool {
    if target[3] & 16 != 0 {
        return (g.canvas.npc_entities[i2][13] & 128) == 0
            && (g.canvas.player_state[12] & 0xFFFF) as i16 as i32 > 0;
    }
    if target[3] & 32 != 0 && target[13] & 2 == 0 && target[3] & 0x10000 == 0 {
        return (g.canvas.npc_entities[i2][13] & 128) == 0 || (target[13] & 128) == 0;
    }
    false
}

/// `c.b:([I)I` — an entity's combat/target tile position, packed `lo|hi<<16` in
/// **double-resolution** tile units (`>> 11`, so 2 units per tile), the anchor the
/// AI stores in a creature's `col 22` waypoint and steps toward in
/// [`move_toward_target`]. The player (`col3 & 16`) uses a fixed sprite anchor
/// (`-1024, -2048`); every other entity reads the sprite offset from its descriptor
/// (`entity_descriptor(row)[2]`, packed `lo|hi`). Distinct from [`combat_position`]
/// (`a.b`, `>> 12` single-resolution) — this is the `c`-class overload the NPC sim uses.
///
/// R8: `row[4] + s2` is an `int` add (wrap) before the arithmetic `>> 11`; the two
/// halves are re-narrowed to signed shorts by [`pack_lo_hi`].
/// (G-16: `c.b:([I)I` had been transliterated TWICE — this fn and a private
/// `occupancy_tile` with byte-identical math; the twin is deleted and its two
/// occupancy-registration callers now share this one owner.)
pub(crate) fn entity_combat_tile(g: &Game, row: &[i32]) -> i32 {
    let (s2, s3) = if row[3] & 16 != 0 {
        (-1024i32, -2048i32)
    } else {
        let desc = entity_descriptor(g, row).expect(
            "entity_combat_tile: a non-player entity has a descriptor (Java NPEs otherwise)",
        );
        (
            (desc[2] & 0xFFFF) as i16 as i32,
            ((desc[2] & MASK_HI) >> 16) as i16 as i32,
        )
    };
    pack_lo_hi(row[4].wrapping_add(s2) >> 11, row[5].wrapping_add(s3) >> 11)
}

/// `a.a:([III)V` — place an entity at tile `(i2, i3)`. Unlinks it first if already
/// linked (`0x2`, only on re-placement — a boundary), writes the packed position
/// to col 0, then links it into the spatial grids if the tile is in bounds.
pub(crate) fn place_entity(g: &mut Game, er: EntityRef, i2: i32, i3: i32) {
    if entity_row(g, er)[3] & 2 != 0 {
        unlink_entity(g, er);
    }
    entity_row_mut(g, er)[0] = pack_lo_hi(i2, i3);
    let r = g.world.dim0;
    let f = g.world.dim1;
    if i2 < 0 || i2 >= r || i3 < 0 || i3 >= f {
        return;
    }
    link_entity(g, er);
}

/// `a.a:([I)V` — link an entity into the head of its tile's `f59a` list: mark it
/// linked (`0x2`), splice the previous head into col 1's low half, set `f59a[y][x]`
/// to this entity's running index (col 2 low half), then stamp the `c.S` occupancy
/// grid ([`register_in_occupancy_grid`]).
///
/// `pub(crate)`: the spawn script opcode 39 (`c.g:([II)V`) links a resolved instance
/// directly (`a.a(nArray8)`) after un-hiding it (increment 37-B).
pub(crate) fn link_entity(g: &mut Game, er: EntityRef) {
    let pos = entity_row(g, er)[0];
    let lo = (pos & 0xFFFF) as i16 as i32; // s2 (tile x)
    let hi = ((pos & MASK_HI) >> 16) as i16 as i32; // s3 (tile y)
    let li = lo as usize;
    let hj = hi as usize;
    let old_head = g.world.entity_spatial_grid[hj][li];
    {
        let row = entity_row_mut(g, er);
        row[3] |= 2;
        row[1] = (row[1] & MASK_HI) | ((old_head as i16 as i32) & 0xFFFF);
    }
    let col2 = entity_row(g, er)[2];
    g.world.entity_spatial_grid[hj][li] = ((col2 & 0xFFFF) as i16) as i32;
    register_in_occupancy_grid(g, er, false);
}

/// The occupancy write both branches share: clear bits 14–15 of `S[idx].col2`
/// (`& -49153` = `& ~0xC000`) then OR in the flag value (`flag & 0xC000`).
fn stamp_occupancy_cell(s: &mut [i32], idx: usize, flag: i32) {
    s[idx] &= -49153;
    s[idx] |= flag & 49152;
}

/// `S[(row*dim0*2*3) + (col*3) + 2]` — the col-2 slot of the occupancy/render grid
/// `c.S` (`= new int[dim1*2 * dim0*2 * 3]`). Faithful `wrapping_mul`/`wrapping_add`
/// (R8 `imul`/`iadd`); the callers gate `col < dim0*2` but only `row <= dim1*2`
/// (an inclusive upper bound — a preserved off-by-one that would AIOOBE on the very
/// last grid row, exactly as the Java `S[…]` deref does; never reached on shipped
/// maps because entities never sit on it).
fn occupancy_index(row: i32, col: i32, dim0: i32) -> usize {
    row.wrapping_mul(dim0)
        .wrapping_mul(2)
        .wrapping_mul(3)
        .wrapping_add(col.wrapping_mul(3))
        .wrapping_add(2) as usize
}

/// `c.b:([IZ)V` — stamp an entity's tile occupancy/collision bits into the `c.S`
/// render/collision grid. Faithful early-return when `c.S` is unallocated
/// (`S == null` ⇒ `tile_render` empty): `build_level` allocates `c.S` only under
/// `a.rebuild_tiles`. Three flag-selected footprints (checked in the Java order):
/// bit `0x10` sprites stamp a 2×2 cell around their anchor; bit `0x20` movable
/// actors stamp their def-bbox-scaled cell; bit `0x1000` blockers stamp their
/// projected bbox with the stronger `0x8000`-block value. The `0x10`/`0x20` writes
/// skip cells already fully blocked (`col2 & 0xC000 == 0x8000`); the `0x1000` write
/// does not. `z2`/the row's `0x8000` flag pick the passable-vs-blocking flag value.
/// R8 shape (the big `imul/iadd/iand/ior/i2s/ishr` sequence) is reproduced with
/// `wrapping_*` and `as i16 as i32` narrows.
pub(crate) fn register_in_occupancy_grid(g: &mut Game, er: EntityRef, z2: bool) {
    if g.canvas.tile_render.is_empty() {
        return; // S == null
    }
    let row = entity_row(g, er).clone(); // iArr — a reference view; copy for the def reads
    let i2 = row[3];
    let dim0 = g.world.dim0;
    let dim1x2 = g.world.dim1.wrapping_mul(2);
    let dim0x2 = dim0.wrapping_mul(2);

    if i2 & 16 != 0 {
        let ib = entity_combat_tile(g, &row);
        let s2 = (ib & 0xFFFF) as i16 as i32;
        let s3 = ((ib & MASK_HI) >> 16) as i16 as i32;
        let i3 = s2 + 1;
        let i4 = s3 + 1;
        let i5 = if z2 { 0 } else { 16384 };
        let s = &mut g.canvas.tile_render;
        for i6 in s3..=i4 {
            for i7 in s2..=i3 {
                if i6 >= 0 && i7 >= 0 && i6 <= dim1x2 && i7 < dim0x2 {
                    let idx = occupancy_index(i6, i7, dim0);
                    if s[idx] & 49152 != 32768 {
                        stamp_occupancy_cell(s, idx, i5);
                    }
                }
            }
        }
        // iArr[3] = i2 — a no-op (i2 == the value already at row[3]); omitted.
        return;
    }

    if i2 & 32 != 0 {
        let (d2, d3) = {
            let desc = entity_descriptor(g, &row).expect("register: 0x20 entity has no def row");
            (desc[2], desc[3])
        };
        let ib2 = entity_combat_tile(g, &row);
        let s4 = (ib2 & 0xFFFF) as i16 as i32;
        let s5 = ((ib2 & MASK_HI) >> 16) as i16 as i32;
        let i10 = s4 + (((d3 & 0xFFFF) as i16 as i32 - (d2 & 0xFFFF) as i16 as i32) >> 11);
        let i11 = s5
            + ((((d3 & MASK_HI) >> 16) as i16 as i32 - ((d2 & MASK_HI) >> 16) as i16 as i32) >> 11);
        let i12 = if z2 || (i2 & 32768) != 0 { 0 } else { 16384 };
        let s = &mut g.canvas.tile_render;
        for i13 in s5..=i11 {
            for i14 in s4..=i10 {
                if i13 >= 0 && i14 >= 0 && i13 <= dim1x2 && i14 < dim0x2 {
                    let idx = occupancy_index(i13, i14, dim0);
                    if s[idx] & 49152 != 32768 {
                        stamp_occupancy_cell(s, idx, i12);
                    }
                }
            }
        }
        return;
    }

    if i2 & 4096 != 0 {
        let (d2, d3) = {
            let desc = entity_descriptor(g, &row).expect("register: 0x1000 entity has no def row");
            (desc[2], desc[3])
        };
        // a.c(iArr, a.q): entity_point writes the a.q scratch; the port returns it.
        let q = entity_point(&row);
        let i17 = q[0].wrapping_add((d2 & 0xFFFF) as i16 as i32) >> 11;
        let i18 = q[1].wrapping_add(((d2 & MASK_HI) >> 16) as i16 as i32) >> 11;
        let i19 = q[0].wrapping_add((d3 & 0xFFFF) as i16 as i32) >> 11;
        let i20 = q[1].wrapping_add(((d3 & MASK_HI) >> 16) as i16 as i32) >> 11;
        let i21 = if z2 || (i2 & 32768) != 0 {
            16384
        } else {
            32768
        };
        let s = &mut g.canvas.tile_render;
        for i22 in i18..=i20 {
            for i23 in i17..=i19 {
                if i22 >= 0 && i23 >= 0 && i22 <= dim1x2 && i23 < dim0x2 {
                    let idx = occupancy_index(i22, i23, dim0);
                    stamp_occupancy_cell(s, idx, i21);
                }
            }
        }
        // iArr[3] = i2 — a no-op; omitted.
    }
}

/// `a.d[0]` — the player entity reference (the single `c.w` record). Its running
/// index in the master table `a.d` is 0, so it is the [`EntityRef`] the movement
/// tick moves.
pub(crate) const PLAYER: EntityRef = EntityRef {
    src: EntitySource::Player,
    row: 0,
};

/// `a.b:([I)V` (jadx `m34b`) — unlink an entity from its `f59a` tile list before it
/// is re-placed. Walk the tile's list to the node just before this entity, splice
/// it out (its predecessor's next-link, or the head, points past it), clear its
/// link bit `0x2`, set its own next-link low half to `0xFFFF`, then re-stamp the
/// occupancy grid (`register_in_occupancy_grid`, `z2 = true`). Identity in the walk
/// (`d[i4] != iArr`) is [`EntityRef`] equality — each `a.d` slot is a distinct
/// owner+row, so the aliasing test is faithful. Reached now by the movement tick and
/// by [`crate::npc::init_entities_after_load`]'s dead-quest-creature hide path.
pub(crate) fn unlink_entity(g: &mut Game, er: EntityRef) {
    let pos = entity_row(g, er)[0];
    let s2 = (pos & 0xFFFF) as i16 as i32; // tile x
    let s3 = ((pos & MASK_HI) >> 16) as i16 as i32; // tile y
    entity_row_mut(g, er)[3] &= -3; // clear the 0x2 link bit
    let mut i3 = -1i32;
    let mut i4 = g.world.entity_spatial_grid[s3 as usize][s2 as usize];
    while i4 != -1 && g.world.entities[i4 as usize] != er {
        i3 = i4;
        i4 = (entity_row(g, g.world.entities[i4 as usize])[1] & 0xFFFF) as i16 as i32;
    }
    let s4 = (entity_row(g, er)[1] & 0xFFFF) as i16 as i32; // this entity's next-link
    if i3 != -1 {
        let pred = g.world.entities[i3 as usize];
        let r = entity_row_mut(g, pred);
        r[1] &= MASK_HI;
        r[1] |= s4 & 0xFFFF;
    } else {
        g.world.entity_spatial_grid[s3 as usize][s2 as usize] = s4;
    }
    {
        let r = entity_row_mut(g, er);
        r[1] &= MASK_HI;
        r[1] |= 65535;
    }
    register_in_occupancy_grid(g, er, true); // c.b(iArr, true)
}

/// `c.b:(II)[I` (jadx `m54b`) — resolve a per-category instance-table entry to its
/// owning [`EntityRef`]. The eight categories select the ONE owning table each
/// (R4 — the same rows [`entity_row`]/`a.d` alias), disambiguated by descriptor
/// against the `2-D int[][]` statics (the single obf letters collide with the `1-D`
/// story masks + scalars): `0 → c.i` (`Cat0`), `1 → c.n` (`Cat1`), `2 → c.f115l`
/// (`Object`), `3 → c.f121y` (`Cat2`), `4 → c.f122f` (`Marker`), `5 → c.f116d`
/// (`Item`), `6 → c.q` (`Npc`), `7 → c.f118x` (`Exit`). `default → null` (`None`).
/// The row index is not bounds-checked here — an out-of-range `id` AIOOBEs on the
/// downstream [`entity_row`] deref exactly as the Java `i[i3]` throws (R8; the
/// spawn/despawn/move opcodes never guard it). Increment 37-B.
pub(crate) fn resolve_instance(category: i32, id: i32) -> Option<EntityRef> {
    let src = match category {
        0 => EntitySource::Cat0,   // c.i
        1 => EntitySource::Cat1,   // c.n
        2 => EntitySource::Object, // c.f115l
        3 => EntitySource::Cat2,   // c.f121y
        4 => EntitySource::Marker, // c.f122f
        5 => EntitySource::Item,   // c.f116d
        6 => EntitySource::Npc,    // c.q
        7 => EntitySource::Exit,   // c.f118x
        _ => return None,          // default: null
    };
    Some(EntityRef {
        src,
        row: id as usize,
    })
}

/// `c.b:(III)V` (jadx `m100b`) — reposition NPC `i2` (category 6) to tile `(i3, i4)`.
/// If the entity is currently linked (`0x2`) it is [`unlink_entity`]'d, moved
/// (packed tile in col 0, sub-tile centre `tile*4096 + 2048` in cols 4/5), and
/// [`link_entity`]'d back at the new tile; otherwise the columns are written in
/// place with no world relink. For a `0x20` movable actor it then clears the col-13
/// patrol bits (`0x40`, `0x200`), zeroes the col-24 patrol cursor, and re-evaluates
/// the waypoint path (`m81b`) through [`commit_patrol_path`]. R8: the sub-tile arithmetic is
/// `wrapping_mul`/`wrapping_add` on `int`, and col 0 is the `(short)`-narrowed
/// [`pack_lo_hi`]. Reached by script opcodes 42/43/74 (the `S == null` off-map path
/// of 42/74; opcode 43 unconditionally). Increment 37-B.
pub(crate) fn reposition_npc(g: &mut Game, i2: i32, i3: i32, i4: i32) {
    let er = resolve_instance(6, i2).expect("m100b: category 6 (npc) always resolves");
    let linked = entity_row(g, er)[3] & 2 != 0;
    if linked {
        unlink_entity(g, er); // a.b(iArrM54b)
    }
    {
        let r = entity_row_mut(g, er);
        r[0] = pack_lo_hi(i3, i4);
        r[4] = i3.wrapping_mul(4096).wrapping_add(2048);
        r[5] = i4.wrapping_mul(4096).wrapping_add(2048);
    }
    if linked {
        link_entity(g, er); // a.a(iArrM54b)
    }
    if entity_row(g, er)[3] & 32 != 0 {
        {
            let r = entity_row_mut(g, er);
            r[13] &= -65; // clear the 0x40 patrol-follower bit
            r[13] &= -513; // clear the 0x200 patrol bit
            r[24] = 0; // reset the patrol cursor
        }
        // m81b((short)(iArrM54b[2] >> 16)) — commit the creature's patrol path into the
        // occupancy grid. The argument is the entity's col-2 high short (its running
        // index). Ported increment 38-B.
        let i0 = ((entity_row(g, er)[2] & MASK_HI) >> 16) as i16 as i32;
        commit_patrol_path(g, i0);
    }
}

/// `c.b:(I)V` (jadx `m81b`) — `commit_patrol_path`. Stamp creature `i0`'s patrol path
/// into the `c.S` occupancy grid ([`tile_render`](crate::game::GameCanvas::tile_render)):
/// for each waypoint in its `f123b` aux row
/// ([`creature_aux`](crate::game::GameCanvas::creature_aux)), sweep the creature's
/// def-bbox footprint (width/height from [`entity_descriptor`] cols 2/3, `>> 11` into
/// occupancy-tile units) and, for every occupancy cell the creature ITSELF occupies
/// (`(S[idx] >> 16) & 0xFF == i0`), set the cell's high 16 bits to `0xFFFF` (the patrol
/// marker). A null/empty patrol row is a no-op. Reached by [`reposition_npc`]'s `0x20`
/// tail (opcode 43's live-creature reposition) and — as one step of a larger path
/// materialization — the `c.m80g` pathfinding success. Increment 38-B (replaces the
/// former `reposition_waypoint_boundary`). R8: `>> 11` is `ishr`, each `(short)`/`(byte)`
/// narrow is `as i16`/`as i8 as i32`, the cell index reuses [`occupancy_index`]; the
/// footprint is indexed unguarded exactly as the Java `S[…]` deref (AIOOBE off-grid).
pub(crate) fn commit_patrol_path(g: &mut Game, i0: i32) {
    if g.canvas.creature_aux[i0 as usize].is_empty() {
        return; // f123b[i0] == null
    }
    // q1 = entity_descriptor(q[i0]) — the creature's def bbox corners (cols 2/3).
    let q1 = entity_descriptor(g, &g.canvas.npc_entities[i0 as usize])
        .expect("commit_patrol_path: a 0x20 creature has a def row")
        .clone();
    let i2 = (((q1[3] & 0xFFFF) as i16 as i32) - ((q1[2] & 0xFFFF) as i16 as i32)) >> 11; // width
    let i3 = ((((q1[3] & MASK_HI) >> 16) as i16 as i32)
        - (((q1[2] & MASK_HI) >> 16) as i16 as i32))
        >> 11; // height
    let dim0 = g.world.dim0;
    let waypoints = g.canvas.creature_aux[i0 as usize].len();
    for i4 in 0..waypoints {
        let wp = g.canvas.creature_aux[i0 as usize][i4];
        let i5 = (wp & 0xFFFF) as i16 as i32; // waypoint x
        let i6 = ((wp & MASK_HI) >> 16) as i16 as i32; // waypoint y
        let mut i7 = i6;
        while i7 <= i6 + i3 {
            let mut i8 = i5;
            while i8 <= i5 + i2 {
                let idx = occupancy_index(i7, i8, dim0);
                let occ = ((g.canvas.tile_render[idx] >> 16) & 0xFF) as i8 as i32;
                if occ == i0 {
                    g.canvas.tile_render[idx] &= 0xFFFF; // clear the high 16 bits
                    g.canvas.tile_render[idx] |= 0xFFFF_0000u32 as i32; // set them to 0xFFFF
                }
                i8 += 1;
            }
            i7 += 1;
        }
    }
}

/// `a.b:()I` — read the current area's door-consumed bitmask: `c.n[w[11]]`
/// ([`level_bitmask_n`](crate::game::GameCanvas::level_bitmask_n)) for a real area, or
/// the area-less fallback `a.d:I` (the ONE [`departed_level`](crate::game::World::departed_level)
/// slot; see the finding note) when the player has no area (`w[11] == -1`). Paired with
/// [`door_mask_write`] (`a.a:(I)V`). Increment 38-B.
pub(crate) fn door_mask_read(g: &Game) -> i32 {
    let area = g.canvas.player_state[11];
    if area == -1 {
        g.world.departed_level // a.d
    } else {
        g.canvas.level_bitmask_n[area as usize] // c.n[w[11]]
    }
}

/// `a.a:(I)V` — write the current area's door-consumed bitmask (the write side of
/// [`door_mask_read`]): `c.n[w[11]] = v` for a real area, else `a.d:I = v` (the
/// area-less fallback slot) when `w[11] == -1`. Increment 38-B.
pub(crate) fn door_mask_write(g: &mut Game, v: i32) {
    let area = g.canvas.player_state[11];
    if area == -1 {
        g.world.departed_level = v; // a.d = v
    } else {
        g.canvas.level_bitmask_n[area as usize] = v; // c.n[w[11]] = v
    }
}

/// `c.a:([IZ)V` — set an entity's col-10 redraw flags: bit `0x10000` always, and bit
/// `0x20000` when `z2`. Consumed by the col-10 animation-frame recompute (`c.g:([I)V`).
/// Opcode 47 (CULL) calls it with `z2 = false` just before flagging the entity
/// consumed. Increment 38-B. DISTINCT from `advance_model_anim` (`c.a:([IZ)Z`, the
/// boolean overload) — resolved by descriptor against the bytecode (R10; CFR/jadx
/// mis-render the call as the `Z` overload).
pub(crate) fn mark_entity_anim_dirty(g: &mut Game, er: EntityRef, z2: bool) {
    let row = entity_row_mut(g, er);
    row[10] |= 0x10000;
    if z2 {
        row[10] |= 0x20000;
    }
}

/// `c.a:(II)[I` — pick the topmost pickable OBJECT / region entity at tile `(n1, n2)`.
/// Walks the entity spatial-grid list at that tile (skipping culled `0x100000` rows);
/// for the first entity whose flag bits mark it a region/object it stamps
/// `interaction_target_id` (`ai` = the entity's running index), `pick_object_kind`
/// (`b`), and `pick_object_style` (`V`), and returns that entity's DEFINITION row;
/// otherwise `None`. Every table is the ONE owning def table (R4:
/// [`entity_descriptor`], `def_r/e/p/h/u/c`, `npc_defs`, `def_w`). The returned row is a
/// CLONE — the sole caller ([`probe_interaction`]) is read-only over it (modeling note;
/// the Java returns the live def-row reference). The type-8 door sub-branch calls
/// `offense_by_type` with a null array exactly as the bytecode does — a faithful latent
/// crash (Java NPEs on `row[3]`; here the empty-slice index panics at the same point).
/// Increment 38-B.
pub(crate) fn pick_object_at_tile(g: &mut Game, n1: i32, n2: i32) -> Option<Vec<i32>> {
    if n1 < 0 || n1 >= g.world.dim0 || n2 < 0 || n2 >= g.world.dim1 {
        return None; // 855: out of bounds
    }
    let mut idx = g.world.entity_spatial_grid[n2 as usize][n1 as usize]; // a.a[n2][n1]
    loop {
        if idx == -1 {
            return None; // 855: list exhausted
        }
        let row = entity_row(g, g.world.entities[idx as usize]).clone();
        let flags = row[3];
        if flags & 0x100000 != 0 {
            idx = (row[1] & 0xFFFF) as i16 as i32; // skip culled: next in list
            continue;
        }
        if flags & 0x80000 != 0 {
            g.canvas.interaction_target_id = idx;
            g.canvas.pick_object_kind = 7;
            g.canvas.pick_object_style = 1;
            return entity_descriptor(g, &row).cloned(); // a([I)[I
        }
        if flags & 0x100 != 0 {
            g.canvas.interaction_target_id = idx;
            g.canvas.pick_object_kind = 0;
            g.canvas.pick_object_style = 3;
            return Some(g.canvas.def_r[row[4] as usize].clone());
        }
        if flags & 0x40 != 0 {
            g.canvas.interaction_target_id = idx;
            g.canvas.pick_object_kind = 0;
            g.canvas.pick_object_style = 3;
            return Some(g.canvas.def_e[row[4] as usize].clone());
        }
        if flags & 0x80 != 0 {
            g.canvas.interaction_target_id = idx;
            g.canvas.pick_object_kind = 0;
            g.canvas.pick_object_style = 3;
            return Some(g.canvas.def_p[row[4] as usize].clone());
        }
        if flags & 0x2000 != 0 {
            g.canvas.interaction_target_id = idx;
            g.canvas.pick_object_kind = 0;
            g.canvas.pick_object_style = 3;
            return Some(g.canvas.def_h[row[4] as usize].clone());
        }
        if flags & 0x400 != 0 {
            g.canvas.interaction_target_id = idx;
            g.canvas.pick_object_kind = 0;
            g.canvas.pick_object_style = 3;
            return Some(g.canvas.def_u[row[4] as usize].clone());
        }
        if flags & 0x200 != 0 {
            g.canvas.interaction_target_id = idx;
            g.canvas.pick_object_kind = 0;
            g.canvas.pick_object_style = 3;
            return Some(g.canvas.def_c[row[4] as usize].clone());
        }
        if flags & 0x20 != 0 {
            // creature block (G-20: BOTH col-13 reads live INSIDE the 0x20 gate —
            // Java's `break block22` skips them for every non-creature row, whose
            // narrower category tables never reach col 13):
            // a hostile, non-passive (`col13 & 2 == 0`), non-hidden
            // (`col3 & 0x10000 == 0`) live creature is pickable…
            let ty = ((row[2] & MASK_HI) >> 16) as i16 as i32;
            if crate::npc::entity_def_type_is_hostile(g, ty as usize)
                && row[13] & 2 == 0
                && row[3] & 0x10000 == 0
            {
                g.canvas.interaction_target_id = idx;
                g.canvas.pick_object_kind = 1;
                g.canvas.pick_object_style = 2;
                return Some(g.canvas.npc_defs[row[11] as usize].clone());
            }
            // …and a creature CONTAINER picks only while it holds contents
            // (`Q[i4] hi > 0`).
            if row[13] & 2 != 0 {
                // G-160: retail reads the creature-container's slot from the entity
                // row's OWN col 17 — the bytecode is `a.d[idx][17] & 0xFFFF` -> i2s,
                // with NO call to `a.a:(I[I)I`. The earlier G-43 change routed this
                // through `resolve_container_slot_base` (which reads
                // `npc_entities[source][17]`, `source = row[2] >> 16`) to dodge a
                // `c.Q[-1]` panic, but that is a DIFFERENT slot — the resolver is only
                // the chest-DOOR type-8 pick (G-21) one block down. Faithful to the
                // bytecode this reads col 17 directly (a faithful latent crash if a
                // live creature-container's slot is left -1 by the world build — an
                // upstream inconsistency, not this read). See docs/CROSSWALK_FINDINGS.md.
                let i4 = (row[17] & 0xFFFF) as i16 as i32;
                let i5 = ((g.canvas.container_contents[i4 as usize] & MASK_HI) >> 16) as i16 as i32;
                if i5 > 0 {
                    g.canvas.interaction_target_id = idx;
                    g.canvas.pick_object_kind = 7;
                    g.canvas.pick_object_style = 1;
                    return Some(g.canvas.npc_defs[row[11] as usize].clone());
                }
            }
            // an 0x20 row that picked nothing: next in list (Java `break block23` —
            // the door check below is creature-exclusive).
            idx = (row[1] & 0xFFFF) as i16 as i32;
            continue;
        }
        if flags & 0x1000 != 0 {
            // door: dispatch on the low byte of col 8 (the door TYPE).
            let i4 = (row[8] & 0xFF) as i8 as i32;
            match i4 {
                8 => {
                    // G-21: retail calls a.a:(I[I)I `resolve_container_slot_base(idx,
                    // null)` — the SAME descriptor exists on class c (`offense_by_type`),
                    // and the port had wired that one, probing the wrong table (or
                    // panicking on the null-model empty slice). The chest-door pick asks
                    // for the door's container slot base.
                    let i5 = crate::canvas::resolve_container_slot_base(g, idx, None);
                    // COMPENSATION RETIRED (batch 5): `build_door_stock` (`a.b`)
                    // fills the door slots in build_level; `c.Q` is the built table.
                    let hi =
                        ((g.canvas.container_contents[i5 as usize] & MASK_HI) >> 16) as i16 as i32;
                    if hi == 0 {
                        idx = (row[1] & 0xFFFF) as i16 as i32; // 839: next
                        continue;
                    }
                    g.canvas.pick_object_kind = 7;
                    g.canvas.pick_object_style = 1;
                    g.canvas.interaction_target_id = idx;
                    return Some(g.canvas.def_w[row[4] as usize].clone());
                }
                4 | 5 => {
                    let i6 = ((row[8] >> 8) & 0xFF) as i8 as i32; // door mask index
                    let i7 = door_mask_read(g); // a.b()
                    if i7 & ishl(1, i6) != 0 {
                        if i4 != 4 {
                            idx = (row[1] & 0xFFFF) as i16 as i32; // 839: type-5, bit set → next
                            continue;
                        }
                        g.canvas.pick_object_kind = 7;
                        g.canvas.pick_object_style = 1;
                    } else if i7 & ishl(1, i6.wrapping_add(1)) != 0 {
                        let i8 = ((row[8] >> 16) & 0xFF) as i8 as i32;
                        let i9 = ((row[8] >> 24) & 0xFF) as i8 as i32;
                        g.canvas.pick_object_kind = 6;
                        g.canvas.pick_object_style = 0;
                        if i9 > 0 {
                            g.canvas.pick_object_kind = 4;
                            g.canvas.pick_object_style = 6;
                        }
                        if i8 > 0 {
                            let mut i10 = 0usize;
                            while i10 < g.canvas.inventory[5].len() {
                                let i11 = g.canvas.inventory[5][i10][4];
                                if i11 >= 0 && g.canvas.def_c[i11 as usize][4] == i8 {
                                    g.canvas.pick_object_kind = 5;
                                    g.canvas.pick_object_style = 5;
                                    break;
                                }
                                i10 += 1;
                            }
                        }
                    } else {
                        g.canvas.pick_object_kind = 3;
                        g.canvas.pick_object_style = 4;
                    }
                    g.canvas.interaction_target_id = idx; // 823
                    return Some(g.canvas.def_w[row[4] as usize].clone());
                }
                _ => {
                    idx = (row[1] & 0xFFFF) as i16 as i32; // 1/2/3/6/7/default → 839: next
                    continue;
                }
            }
        }
        idx = (row[1] & 0xFFFF) as i16 as i32; // 839: no region flag matched → next in list
    }
}

/// `c.c:(II)V` — the INTERACTION PROBE (already named `probe_interaction` in
/// `symbols.toml`): scan the tiles in front of the player for a world object and set the
/// interaction target + tooltip. Resets the probe key (`ai`/`b`/`V`) and the scan
/// priority (`o`), then sweeps the 3×3 tile block around `(n1, n2)`, ranking each cell by
/// a facing-relative priority (front cell 2, the facing-axis side cells 1, else 0) and
/// picking the highest-priority object via [`pick_object_at_tile`]. A same-priority tie
/// (`i3`) falls back to walking the tile one step ahead in the facing direction. When the
/// `(ai, b)` probe key changes it rebuilds the tooltip string
/// [`tooltip_text`](crate::game::GameCanvas::tooltip_text) (an optional `"Nx"` count
/// prefix for a `0x100` stack, then the object's localized name) and re-latches marker
/// font slot 6 via [`crate::canvas::set_font_slot`]. Reached by opcode 47 after a CULL.
/// Increment 38-B.
pub fn probe_interaction(g: &mut Game, n1: i32, n2: i32) {
    let mut n1 = n1;
    let mut n2 = n2;
    let mut i2 = false; // found a top-priority object this sweep
    let mut i3 = false; // two objects tied at the top priority (ambiguous)
    let saved_ai = g.canvas.interaction_target_id; // ai
    let saved_b = g.canvas.pick_object_kind; // b
    let mut obj: Option<Vec<i32>> = None;
    g.canvas.interaction_target_id = -1; // ai = -1
    g.canvas.pick_object_kind = -1; // b = -1
    g.canvas.pick_object_style = -1; // V = -1
    g.canvas.probe_scan_priority = -1; // o = -1
    let facing = g.canvas.player_state[30]; // w[30]
    let mut dx = -1;
    while dx < 2 {
        let mut dy = -1;
        while dy < 2 {
            let i8 = if (facing == 0 && dy < 0)
                || (facing == 2 && dy > 0)
                || (facing == 3 && dx < 0)
                || (facing == 1 && dx > 0)
            {
                2
            } else if ((facing == 0 || facing == 2) && dy == 0)
                || ((facing == 3 || facing == 1) && dx == 0)
            {
                1
            } else {
                0
            };
            if i8 >= g.canvas.probe_scan_priority {
                if let Some(cell) = pick_object_at_tile(g, n1 + dx, n2 + dy) {
                    if i8 > g.canvas.probe_scan_priority {
                        i2 = false;
                        i3 = false;
                    }
                    if i2 && i8 == g.canvas.probe_scan_priority {
                        i3 = true;
                    } else {
                        g.canvas.probe_scan_priority = i8;
                        obj = Some(cell);
                        i2 = true;
                    }
                }
            }
            dy += 1;
        }
        dx += 1;
    }
    if i3 {
        g.canvas.interaction_target_id = -1; // ai = -1
        g.canvas.pick_object_kind = -1; // b = -1
        match g.canvas.player_state[30] {
            0 => n2 = n2.wrapping_sub(1),
            1 => n1 = n1.wrapping_add(1),
            2 => n2 = n2.wrapping_add(1),
            3 => n1 = n1.wrapping_sub(1),
            _ => {}
        }
        if n1 < 0 || n1 >= g.world.dim0 || n2 < 0 || n2 >= g.world.dim1 {
            g.canvas.interaction_target_id = -1;
            g.canvas.pick_object_kind = -1;
            return;
        }
        let mut idx = g.world.entity_spatial_grid[n2 as usize][n1 as usize]; // a.a[n2][n1]
        while idx != -1 {
            obj = pick_object_at_tile(g, n1, n2);
            idx = (entity_row(g, g.world.entities[idx as usize])[1] & 0xFFFF) as i16 as i32;
        }
    }
    if saved_ai == g.canvas.interaction_target_id && saved_b == g.canvas.pick_object_kind {
        return; // probe key unchanged
    }
    if g.canvas.interaction_target_id < 0 {
        return; // no object under the probe
    }
    let ai = g.canvas.interaction_target_id as usize;
    g.canvas.tooltip_text = Some(String::new()); // i = ""
    let flags3 = entity_row(g, g.world.entities[ai])[3];
    if flags3 & 0x1000 == 0 && flags3 & 0x80000 == 0 {
        if flags3 & 0x100 != 0 {
            let col6 = entity_row(g, g.world.entities[ai])[6];
            if col6 > 1 {
                // c's constant #793 is "x " WITH the trailing space (G-18): the
                // retail tooltip reads "Nx <name>", not "Nx<name>".
                g.canvas.tooltip_text = Some(format!("{}x ", col6));
            }
        }
        let name_id = obj
            .as_ref()
            .expect("probe_interaction: ai>=0 implies obj set")[0];
        let name = crate::shell_localization::localized_text(g, name_id); // HG.a(obj[0])
        let prefix = g.canvas.tooltip_text.take().unwrap_or_default();
        g.canvas.tooltip_text = Some(format!("{}{}", prefix, name));
    }
    crate::canvas::set_font_slot(g, 6, -2, 0); // f(6, -2, 0)
}

// ===========================================================================
// Movement + collision (increment 12) — the "player walks" slice.
//
// The player-movement tick `player_move_tick` (`c.Z`) consumes the movement-intent
// flags `crate::input` wrote in `Y`'s case-6 arm and steps `player_state` on the
// tile grid via the class-`a` collision move `move_entity` (`a.a:([III)I`), which
// respects the tile-map walkability grid (`tile_walkable`, `c.f:(II)Z`) and the
// entity spatial grid `f59a`. The deep-sim tail of `Z` (combat targeting, the
// walk animation, the camera) and the post-cross trigger scans are recorded
// boundaries. Every method here is bounded geometry/grid code — no AI/script sim.
// ===========================================================================

/// `c.f:(II)Z` — is tile `(i2, i3)` walkable? True iff the tile is in bounds, its
/// `a.b` (tile_map) cell has bit `0x8000` set, and its low byte is not `0xFF`
/// (`255`). Faithful short-circuit order (bounds before index). Shape `[iand,iand]`.
fn tile_walkable(g: &Game, i2: i32, i3: i32) -> bool {
    if i2 < 0 || i3 < 0 {
        return false;
    }
    let b = &g.world.tile_map;
    (i3 as usize) < b.len()
        && (i2 as usize) < b[i3 as usize].len()
        && (b[i3 as usize][i2 as usize] & 32768) != 0
        && (b[i3 as usize][i2 as usize] & 255) != 255
}

/// `a.d:([I[I)V` — an entity's fixed-point bounding box `[x0, y0, x1, y1]`. Centres
/// via [`entity_point`] (`a.c`), then applies the flag-selected half-extents: bit
/// `0x10` a fixed `(-1024,-2048)…(1024,256)`; bit `0x20` the `npc_defs[col 11]`
/// cols 2/3; bit `0x1000` the `def_w[col 4]` cols 2/3 (each a packed lo/hi pair).
/// The later flags overwrite the earlier, matching the sequential Java `if`s. A
/// value-returning port of the `a.d` global write (assigned into the World scratch
/// at the call site to preserve the persistent-scratch semantics, R4).
fn entity_bbox(g: &Game, row: &[i32]) -> [i32; 4] {
    let c = entity_point(row);
    let (mut s2, mut s3, mut s4, mut s5) = (0i32, 0i32, 0i32, 0i32);
    if row[3] & 16 != 0 {
        s2 = -1024;
        s3 = 1024;
        s4 = -2048;
        s5 = 256;
    }
    if row[3] & 32 != 0 {
        let d = &g.canvas.npc_defs[row[11] as usize];
        s2 = (d[2] & 0xFFFF) as i16 as i32;
        s4 = ((d[2] & MASK_HI) >> 16) as i16 as i32;
        s3 = (d[3] & 0xFFFF) as i16 as i32;
        s5 = ((d[3] & MASK_HI) >> 16) as i16 as i32;
    }
    if row[3] & 4096 != 0 {
        let d = &g.canvas.def_w[row[4] as usize];
        s2 = (d[2] & 0xFFFF) as i16 as i32;
        s4 = ((d[2] & MASK_HI) >> 16) as i16 as i32;
        s3 = (d[3] & 0xFFFF) as i16 as i32;
        s5 = ((d[3] & MASK_HI) >> 16) as i16 as i32;
    }
    [
        c[0].wrapping_add(s2),
        c[1].wrapping_add(s4),
        c[0].wrapping_add(s3),
        c[1].wrapping_add(s5),
    ]
}

/// `a.b:([I[I)V` — the centre `[cx, cy]` of an entity's bounding box.
pub(crate) fn bbox_center(g: &Game, row: &[i32]) -> [i32; 2] {
    let k = entity_bbox(g, row);
    [k[2].wrapping_add(k[0]) >> 1, k[3].wrapping_add(k[1]) >> 1]
}

/// `a.a:([I[I)V` — an entity's fixed-point **render point** `[x, y, z]`: the
/// `(x, y)` reference point via [`entity_point`] (`a.c`), plus the elevation `z`.
/// Creatures/exit-class rows (`0x1000`) raise by `col6 * 4096`; every other entity
/// stays ground-level (`z = 0`). The render (`render_entity`, `c.a([IZ)`) projects
/// this into screen pixels as `x * a.i >> 12`, `(y - z) * a.i >> 12`.
/// Numeric shape `[iand, imul]` (the `0x1000` flag test + the `col6 * 4096`).
pub(crate) fn entity_project(row: &[i32]) -> [i32; 3] {
    let p = entity_point(row);
    let mut e = [p[0], p[1], 0];
    if row[3] & 0x1000 != 0 {
        e[2] = row[6].wrapping_mul(4096);
    }
    e
}

/// `a.c:([I)I` — an entity's **depth key** for the world z-sort. Creatures/exit-class
/// rows (`0x1000`) key on their reference-point `y` ([`entity_point`]`[1]`) plus the
/// descriptor's depth bias ([`entity_descriptor`]`[4]`); every other entity keys on
/// the bottom edge of its bounding box ([`entity_bbox`]`[3]`, the `y1`). Smaller key
/// = drawn first (farther back). Numeric shape `[iand, iadd]` (the flag test + the
/// `y + bias` add).
pub(crate) fn entity_depth_key(g: &Game, row: &[i32]) -> i32 {
    if row[3] & 0x1000 != 0 {
        let t = entity_point(row); // a.c(nArray, t)
        let n = t[1];
        // c.a(nArray) — the descriptor is always present for a 0x1000 row (def_w).
        let desc = entity_descriptor(g, row).expect("0x1000 entity has a def_w descriptor");
        return n.wrapping_add(desc[4]);
    }
    let v = entity_bbox(g, row); // a.d(nArray, v)
    v[3]
}

/// `a.a:([I[I)Z` (jadx `m33a`) — do bounding boxes `a` and `b` overlap (inclusive)?
fn bbox_intersect(a: &[i32; 4], b: &[i32; 4]) -> bool {
    a[0] <= b[2] && a[1] <= b[3] && a[2] >= b[0] && a[3] >= b[1]
}

/// `a.a:([I[II)Z` — the z8 combat tree's attack-reach / reachability probe: does the
/// attacker's bounding box (`a.d(nArray)`), expanded by `n` on every side, overlap the
/// target's (`a.d(nArray2)`)? Faithful `wrapping_*` (R8) over [`entity_bbox`] +
/// [`bbox_intersect`]. Used by the melee damage method (`c.a:([I[I[I)`) as the hit-reach
/// gate and by the z8 approach arm.
pub(crate) fn reachable_within(g: &Game, attacker: &[i32], target: &[i32], n: i32) -> bool {
    let mut r = entity_bbox(g, attacker);
    let l = entity_bbox(g, target);
    r[0] = r[0].wrapping_sub(n);
    r[1] = r[1].wrapping_sub(n);
    r[2] = r[2].wrapping_add(n);
    r[3] = r[3].wrapping_add(n);
    bbox_intersect(&r, &l)
}

/// `a.a:([I I)I` — scan the entity spatial grid `f59a` over the tiles the bounding
/// box `bbox` (± a 6-tile margin) covers and thread every entity whose col-3 flags
/// intersect `i2` AND whose own bbox overlaps `bbox` onto a temporary list (through
/// each row's col-1 HIGH half), returning its head (a running index) or -1. The
/// `f59a` walk itself threads col-1 LOW half (untouched). `i2 == 0` returns -1.
pub(crate) fn scan_entities(g: &mut Game, bbox: &[i32; 4], i2: i32) -> i32 {
    if i2 == 0 {
        return -1;
    }
    let mut i3 = -1i32;
    let mut i4 = (bbox[0] >> 12) - 6;
    let mut i5 = (bbox[1] >> 12) - 6;
    let mut i6 = (bbox[2] >> 12) + 6;
    let mut i7 = (bbox[3] >> 12) + 6;
    if i4 < 0 {
        i4 = 0;
    }
    if i5 < 0 {
        i5 = 0;
    }
    if i6 > g.world.dim0 {
        i6 = g.world.dim0;
    }
    if i7 > g.world.dim1 {
        i7 = g.world.dim1;
    }
    let mut i8 = i5;
    while i8 < i7 {
        let mut i9 = i4;
        while i9 < i6 {
            let mut i10 = g.world.entity_spatial_grid[i8 as usize][i9 as usize];
            loop {
                let i11 = i10;
                if i11 == -1 {
                    break;
                }
                let er = g.world.entities[i11 as usize];
                let row = entity_row(g, er).clone();
                if (i2 & row[3]) == 0 {
                    i10 = (row[1] & 0xFFFF) as i16 as i32;
                } else {
                    let f60a = entity_bbox(g, &row);
                    g.world.scratch_f60a = f60a;
                    if bbox_intersect(bbox, &f60a) {
                        {
                            let r = entity_row_mut(g, er);
                            r[1] &= 65535;
                            r[1] |= ((i3 as i16 as i32) << 16) & MASK_HI;
                        }
                        i3 = i11;
                        i10 = (entity_row(g, er)[1] & 0xFFFF) as i16 as i32;
                    } else {
                        i10 = (row[1] & 0xFFFF) as i16 as i32;
                    }
                }
            }
            i9 += 1;
        }
        i8 += 1;
    }
    i3
}

/// `a.a:([I ZZ)I` — the wall-slide probe. Scan the leading edge of bounding box
/// `iarr` (right/left column when `z2`, else bottom/top row; `z3` picks the far
/// edge) and, for each blocked tile whose neighbour on the perpendicular is open,
/// OR in bit 1 (the near side) or bit 2 (the far side). The returned mask drives the
/// caller's slide redirection. Pure `tile_walkable` reads.
fn edge_slide(g: &Game, iarr: &[i32; 4], z2: bool, z3: bool) -> i32 {
    let mut i2 = 0i32;
    let i3 = iarr[0].wrapping_add(iarr[2]) >> 1;
    let i4 = iarr[1].wrapping_add(iarr[3]) >> 1;
    let mut i5 = iarr[0] >> 12;
    let mut i6 = iarr[1] >> 12;
    let mut i7 = iarr[2] >> 12;
    let mut i8 = iarr[3] >> 12;
    if i5 < 0 {
        i5 = 0;
    }
    if i6 < 0 {
        i6 = 0;
    }
    if i7 >= g.world.dim0 {
        i7 = g.world.dim0 - 1;
    }
    if i8 >= g.world.dim1 {
        i8 = g.world.dim1 - 1;
    }
    if z2 {
        let i9 = if z3 { i7 } else { i5 };
        let mut i10 = i6;
        while i10 <= i8 {
            if !tile_walkable(g, i9, i10) {
                if i4 < i10.wrapping_mul(4096).wrapping_add(2048) {
                    if tile_walkable(g, i9, i10 - 1) {
                        i2 |= 1;
                    }
                } else if tile_walkable(g, i9, i10 + 1) {
                    i2 |= 2;
                }
            }
            i10 += 1;
        }
    } else {
        let i11 = if z3 { i8 } else { i6 };
        let mut i12 = i5;
        while i12 <= i7 {
            if !tile_walkable(g, i12, i11) {
                if i3 < i12.wrapping_mul(4096).wrapping_add(2048) {
                    if tile_walkable(g, i12 - 1, i11) {
                        i2 |= 1;
                    }
                } else if tile_walkable(g, i12 + 1, i11) {
                    i2 |= 2;
                }
            }
            i12 += 1;
        }
    }
    i2
}

/// `a.a:([IIII)I` — move entity `er`'s coordinate `i3` (col 4 = x, or 5 = y) to
/// `i2`, checking the destination against the tile-map walkability (`tile_walkable`
/// over the new bounding box's tiles) and blocking entities in `f59a`. On a wall
/// (any covered tile unwalkable) or out of bounds the coordinate is restored and it
/// returns -1; a blocking entity returns that entity's index (and restores); a clear
/// move keeps the new coordinate and returns -2. `i5` selects the axis (0 = x,
/// 1 = y) for the entity-centre comparison. Uses the persistent World scratch
/// (`scratch_o`/`_f62p`/`_h`/`_f61b`); `scratch_h` reads the STALE `scratch_f62p`.
fn axis_move(g: &mut Game, er: EntityRef, i2: i32, i3: usize, i4: i32, i5: usize) -> i32 {
    let mut i7 = -2i32;
    let i8 = entity_row(g, er)[i3]; // old coordinate
    g.world.scratch_o = entity_bbox(g, &entity_row(g, er).clone()); // d(iArr, o) at old pos
    g.world.scratch_h[0] = g.world.scratch_f62p[0].wrapping_add(g.world.scratch_f62p[2]) >> 1;
    g.world.scratch_h[1] = g.world.scratch_f62p[1].wrapping_add(g.world.scratch_f62p[3]) >> 1;
    entity_row_mut(g, er)[i3] = i2; // move
    g.world.scratch_f62p = entity_bbox(g, &entity_row(g, er).clone()); // d(iArr, f62p) at new pos
    let f62p = g.world.scratch_f62p;
    if f62p[0] < 0
        || f62p[1] < 0
        || f62p[2] >= g.world.dim0.wrapping_mul(4096)
        || f62p[3] >= g.world.dim1.wrapping_mul(4096)
    {
        entity_row_mut(g, er)[i3] = i8;
        return -1;
    }
    let i9 = f62p[0] >> 12;
    let i10 = f62p[1] >> 12;
    let i11 = f62p[2] >> 12;
    let i12 = f62p[3] >> 12;
    let mut i13 = i9;
    while i13 <= i11 {
        let mut i14 = i10;
        while i14 <= i12 {
            if !tile_walkable(g, i13, i14) {
                entity_row_mut(g, er)[i3] = i8;
                return -1;
            }
            i14 += 1;
        }
        i13 += 1;
    }
    // Flag the entities the pre-move box overlaps that lie on the leading side.
    let o = g.world.scratch_o;
    let mut ia = scan_entities(g, &o, i4);
    while ia != -1 {
        let er2 = g.world.entities[ia as usize];
        g.world.scratch_f61b = bbox_center(g, &entity_row(g, er2).clone());
        if (i8 < i2 && g.world.scratch_f61b[i5] <= g.world.scratch_h[i5])
            || (i8 > i2 && g.world.scratch_f61b[i5] >= g.world.scratch_h[i5])
        {
            entity_row_mut(g, er2)[3] |= 2097152;
        }
        ia = (entity_row(g, er2)[1] & MASK_HI) >> 16;
        ia = ia as i16 as i32;
    }
    // A blocking entity (a wall entity 0x8000, or one just flagged 0x200000) in the
    // new box stops the move.
    let f62p_box = g.world.scratch_f62p;
    let mut ia2 = scan_entities(g, &f62p_box, i4);
    let mut i6;
    loop {
        i6 = ia2;
        if i6 == -1 {
            break;
        }
        let row3 = entity_row(g, g.world.entities[i6 as usize])[3];
        if (row3 & 32768) == 0 && (row3 & 2097152) == 0 {
            break;
        }
        ia2 = (entity_row(g, g.world.entities[i6 as usize])[1] & MASK_HI) >> 16;
        ia2 = ia2 as i16 as i32;
    }
    if i6 != -1 {
        i7 = i6;
        entity_row_mut(g, er)[i3] = i8;
    }
    // Clear the temporary 0x200000 flags on the pre-move scan list.
    let o2 = g.world.scratch_o;
    let mut ia3 = scan_entities(g, &o2, i4);
    while ia3 != -1 {
        let er3 = g.world.entities[ia3 as usize];
        entity_row_mut(g, er3)[3] &= -2097153;
        ia3 = (entity_row(g, er3)[1] & MASK_HI) >> 16;
        ia3 = ia3 as i16 as i32;
    }
    i7
}

/// `a.a:([III)I` — move entity `er` toward fixed-point `(i2, i3)` with entity-flag
/// mask `i4`, resolving tile and entity collision. Returns -2 on a clear move, -1
/// when blocked (or out of bounds), or a blocking entity's running index. Non-movable
/// entities (`col 3 & 0x8 == 0`) and no-op moves return -2 immediately. A single-axis
/// move (`i5 == i2 || i6 == i3`) runs the entity sweep + wall-slide resolution before
/// the per-axis [`axis_move`]s; a diagonal splits into both axes. Unlinks from `f59a`
/// first ([`unlink_entity`]) and relinks ([`link_entity`]) after, updating the packed
/// tile position (col 0).
fn move_entity(g: &mut Game, er: EntityRef, mut i2: i32, mut i3: i32, i4: i32) -> i32 {
    if entity_row(g, er)[3] & 8 == 0 {
        return -2;
    }
    let i5 = entity_row(g, er)[4];
    let i6 = entity_row(g, er)[5];
    if i5 == i2 && i6 == i3 {
        return -2;
    }
    let mut z2 = false;
    let mut i7 = -1i32;
    unlink_entity(g, er);
    let mut z3 = false;
    let mut z4 = false;
    if i5 == i2 || i6 == i3 {
        let mut z5 = true;
        let mut z6 = true;
        let mut z7 = false;
        g.world.scratch_s = entity_bbox(g, &entity_row(g, er).clone()); // d(iArr, s)
        let s0 = g.world.scratch_s;
        let mut ia2 = scan_entities(g, &s0, i4);
        while ia2 != -1 {
            entity_row_mut(g, g.world.entities[ia2 as usize])[3] |= 2097152;
            ia2 = (entity_row(g, g.world.entities[ia2 as usize])[1] & MASK_HI) >> 16;
            ia2 = ia2 as i16 as i32;
        }
        g.world.scratch_x[0] = g.world.scratch_s[0].wrapping_add(g.world.scratch_s[2]) >> 1;
        g.world.scratch_x[1] = g.world.scratch_s[1].wrapping_add(g.world.scratch_s[3]) >> 1;
        let ia;
        if i2 != i5 {
            if i2 < i5 {
                g.world.scratch_s[0] = g.world.scratch_s[0].wrapping_add(i2.wrapping_sub(i5));
                ia = edge_slide(g, &g.world.scratch_s, true, false);
            } else {
                g.world.scratch_s[2] = g.world.scratch_s[2].wrapping_add(i2.wrapping_sub(i5));
                ia = edge_slide(g, &g.world.scratch_s, true, true);
            }
            z3 = true;
        } else {
            if i3 < i6 {
                g.world.scratch_s[1] = g.world.scratch_s[1].wrapping_add(i3.wrapping_sub(i6));
                ia = edge_slide(g, &g.world.scratch_s, false, false);
            } else {
                g.world.scratch_s[3] = g.world.scratch_s[3].wrapping_add(i3.wrapping_sub(i6));
                ia = edge_slide(g, &g.world.scratch_s, false, true);
            }
            z4 = true;
        }
        match ia {
            0 => {}
            1 => {
                z7 = true;
                z5 = false;
            }
            2 => {
                z7 = true;
                z6 = false;
            }
            _ => {
                z7 = true;
                z5 = false;
                z6 = false;
            }
        }
        let s1 = g.world.scratch_s;
        let ia3 = scan_entities(g, &s1, i4);
        let mut i9 = ia3;
        if ia3 != -1 {
            while i9 != -1 {
                let er2 = g.world.entities[i9 as usize];
                let row3 = entity_row(g, er2)[3];
                if (row3 & 2097152) != 0 {
                    entity_row_mut(g, er2)[3] &= -2097153;
                    i9 = ((entity_row(g, er2)[1] & MASK_HI) >> 16) as i16 as i32;
                } else if (row3 & 32768) != 0 {
                    i9 = ((entity_row(g, er2)[1] & MASK_HI) >> 16) as i16 as i32;
                } else if (row3 & 4096) == 0 || (entity_row(g, er2)[8] & 0xFFFF) as i16 as i32 <= 0
                {
                    z7 = true;
                    g.world.scratch_f63d = bbox_center(g, &entity_row(g, er2).clone());
                    if z3 {
                        if g.world.scratch_f63d[1] > g.world.scratch_x[1] {
                            z5 = false;
                        } else {
                            z6 = false;
                        }
                    } else if g.world.scratch_f63d[0] > g.world.scratch_x[0] {
                        z5 = false;
                    } else {
                        z6 = false;
                    }
                    i9 = ((entity_row(g, er2)[1] & MASK_HI) >> 16) as i16 as i32;
                } else {
                    i9 = ((entity_row(g, er2)[1] & MASK_HI) >> 16) as i16 as i32;
                }
            }
        }
        if z7 {
            if z5 {
                if z3 {
                    z3 = false;
                    z4 = true;
                    i3 = i3.wrapping_add(i2.wrapping_sub(i5).wrapping_abs());
                    i2 = i5;
                } else {
                    z3 = true;
                    z4 = false;
                    i2 = i2.wrapping_add(i3.wrapping_sub(i6).wrapping_abs());
                    i3 = i6;
                }
            }
            if z6 {
                if z3 {
                    z3 = false;
                    z4 = true;
                    i3 = i3.wrapping_sub(i2.wrapping_sub(i5).wrapping_abs());
                    i2 = i5;
                } else {
                    z3 = true;
                    z4 = false;
                    i2 = i2.wrapping_sub(i3.wrapping_sub(i6).wrapping_abs());
                    i3 = i6;
                }
            }
        }
    } else {
        z3 = true;
        z4 = true;
    }
    if i2 < 0
        || i3 < 0
        || i2 >= g.world.dim0.wrapping_mul(4096)
        || i3 >= g.world.dim1.wrapping_mul(4096)
    {
        link_entity(g, er);
        return -1;
    }
    if z3 {
        let ia4 = axis_move(g, er, i2, 4, i4, 0);
        if ia4 == -1 {
            z2 = true;
        } else if ia4 >= 0 {
            i7 = ia4;
        }
    }
    if z4 {
        let ia5 = axis_move(g, er, i3, 5, i4, 1);
        if ia5 == -1 {
            z2 = true;
        } else if ia5 >= 0 {
            i7 = ia5;
        }
    }
    let lo = (entity_row(g, er)[4] >> 12) as i16 as i32;
    let hi = (entity_row(g, er)[5] >> 12) as i16 as i32;
    entity_row_mut(g, er)[0] = pack_lo_hi(lo, hi);
    link_entity(g, er);
    if i7 != -1 {
        return i7;
    }
    if z2 {
        -1
    } else {
        -2
    }
}

/// `c.m58g:(I)I` — integer square root of `i2` via the `magnitude_lut` (`c.B`),
/// with a Newton refinement for larger inputs. Reached only by diagonal movement
/// (and the distance helpers). `i2 / i4` etc. are positive-operand divisions (plain
/// `/`); the `i*i` refinement compares use `wrapping_mul` (Java `int` overflow).
pub(crate) fn msqrt(g: &Game, i2: i32) -> i32 {
    let b = &g.canvas.magnitude_lut;
    if i2 < 65536 {
        if i2 < 256 {
            if i2 >= 0 {
                return b[i2 as usize] >> 4;
            }
            return -1;
        }
        let i3 = if i2 >= 4096 {
            if i2 >= 16384 {
                b[(i2 >> 8) as usize] + 1
            } else {
                (b[(i2 >> 6) as usize] >> 1) + 1
            }
        } else if i2 >= 1024 {
            (b[(i2 >> 4) as usize] >> 2) + 1
        } else {
            (b[(i2 >> 2) as usize] >> 3) + 1
        };
        return if i3.wrapping_mul(i3) > i2 { i3 - 1 } else { i3 };
    }
    if i2 < 16777216 {
        let i4 = if i2 >= 1048576 {
            if i2 >= 4194304 {
                b[(i2 >> 16) as usize] << 4
            } else {
                b[(i2 >> 14) as usize] << 3
            }
        } else if i2 >= 262144 {
            b[(i2 >> 12) as usize] << 2
        } else {
            b[(i2 >> 10) as usize] << 1
        };
        let i6 = ((i4 + 1) + (i2 / i4)) >> 1;
        return if i6.wrapping_mul(i6) > i2 { i6 - 1 } else { i6 };
    }
    let i5 = if i2 >= 268435456 {
        if i2 >= 1073741824 {
            b[(i2 >> 24) as usize] << 8
        } else {
            b[(i2 >> 22) as usize] << 7
        }
    } else if i2 >= 67108864 {
        b[(i2 >> 20) as usize] << 6
    } else {
        b[(i2 >> 18) as usize] << 5
    };
    let i7 = ((i5 + 1) + (i2 / i5)) >> 1;
    let i8 = ((i7 + 1) + (i2 / i7)) >> 1;
    if i8.wrapping_mul(i8) > i2 {
        i8 - 1
    } else {
        i8
    }
}

// ===========================================================================
// The move-toward-target NPC behavior arm (increment 14) — `c.w`'s straight-line
// movement, `c.m77e`. It reuses the ported collision chain (`move_entity`,
// `tile_walkable`, `scan_entities`, `entity_bbox`, `entity_descriptor`) plus the
// path-clearance raycast `los_clear` and the segment-clip `segment_clip` ported
// here. The NPC iteration + guard skeleton and the predicate block that route to it
// live in `crate::npc`; this is the arm those route to (`npc::dispatch_entity_behavior`
// under the visible `z9 && col13 & 0x4000` guard).
// ===========================================================================

/// `c.a:([I[I)J` — squared distance between two fixed-point points (cols 0/1). The
/// subtractions are `int` (wrap before widening, R8) then widened to `long` for the
/// non-overflowing square-sum, exactly as Java's `long j = iArr[0] - iArr2[0]; …`.
pub(crate) fn dist_sq(a: &[i32], b: &[i32]) -> i64 {
    let dx = a[0].wrapping_sub(b[0]) as i64;
    let dy = a[1].wrapping_sub(b[1]) as i64;
    dx * dx + dy * dy
}

/// `a.a:(IIII[I[I)Z` — clip the segment `(i2,i3)→(i4,i5)` against the axis-aligned
/// box `iarr` `[x0,y0,x1,y1]`, writing the entry/clear point into `out` and returning
/// whether the segment crosses a near edge of the box. A pure geometric primitive
/// (no game state). R8: each interpolation widens to `i64` before the multiply; the
/// two divisors (`i4-i2`, `i5-i3`) are non-zero on the guarded branches.
fn segment_clip(i2: i32, i3: i32, i4in: i32, i5in: i32, iarr: &[i32], out: &mut [i32; 2]) -> bool {
    let mut i4 = i4in;
    let mut i5 = i5in;
    let mut i8 = 0i32;
    let mut i9 = 0i32;
    let mut z2 = false;
    let mut z3 = false;
    let mut z4 = false;
    let i10 = i4 - i2;
    if i10 < 0 && iarr[2] <= i2 && iarr[2] >= i4 {
        i8 = iarr[2] - i2;
        z2 = true;
    }
    if i10 > 0 && iarr[0] >= i2 && iarr[0] <= i4 {
        i8 = iarr[0] - i2;
        z2 = true;
    }
    if z2 {
        let i7 = i3 + ((i5 - i3) as i64 * i8 as i64 / (i4 - i2) as i64) as i32;
        if i7 >= iarr[1] && i7 <= iarr[3] {
            i4 = i2 + i8;
            i5 = i7;
            z4 = true;
        }
    }
    let i11 = i5 - i3;
    if i11 < 0 && iarr[3] <= i3 && iarr[3] >= i5 {
        i9 = iarr[3] - i3;
        z3 = true;
    }
    if i11 > 0 && iarr[1] >= i3 && iarr[1] <= i5 {
        i9 = iarr[1] - i3;
        z3 = true;
    }
    if z3 {
        let i6 = i2 + ((i4 - i2) as i64 * i9 as i64 / (i5 - i3) as i64) as i32;
        if i6 >= iarr[0] && i6 <= iarr[2] {
            i4 = i6;
            i5 = i3 + i9;
            z4 = true;
        }
    }
    out[0] = i4;
    out[1] = i5;
    z4
}

/// `a.a:(IIIII[I)I` — `los_clear_default`: the non-scanning forwarder to
/// [`los_clear`] (`z2 = false` — passable object-defs are NOT skipped). The one
/// retail caller is the NPC move's pathfinding gate ([`move_toward_target`]).
pub(crate) fn los_clear_default(
    g: &mut Game,
    i2: i32,
    i3: i32,
    i4: i32,
    i5: i32,
    i6: i32,
    out: &mut [i32; 2],
) -> i32 {
    los_clear(g, i2, i3, i4, i5, i6, out, false)
}

/// `a.a:(IIIII[IZ)I` — the path-clearance raycast from `(i2,i3)` toward `(i4,i5)`
/// (fixed-point) with entity mask `i6`. Sweeps the four axis directions, clamping the
/// reach at the first unwalkable tile ([`tile_walkable`]) and setting the wall flag,
/// then scans the swept box's entities ([`scan_entities`] + [`segment_clip`], skipping
/// wall-entities `0x8000` and — when `z2` — passable object-defs via `def_w[·][5]`).
/// Writes the clear point into `out`. Returns -2 on a fully clear line, -1 when a tile
/// wall clipped it, else the blocking entity's running index. R8: the interpolation
/// widens to `i64` before the multiply (Java `(long)… * (long)…`); `i·%4096` is the
/// tile offset of a non-negative in-world coordinate.
#[allow(clippy::too_many_arguments)]
pub(crate) fn los_clear(
    g: &mut Game,
    i2: i32,
    i3: i32,
    i4in: i32,
    i5in: i32,
    i6: i32,
    out: &mut [i32; 2],
    z2: bool,
) -> i32 {
    let mut i4 = i4in;
    let mut i5 = i5in;
    let mut z3 = false;
    let mut z4 = false;
    let mut i7 = -2i32;
    if i5 - i3 > 0 {
        let mut i8 = i3;
        let mut i9 = 4096 - (i3 % 4096);
        loop {
            let i10 = i8 + i9;
            if i10 >= i5 {
                break;
            }
            let i11 = i2 + ((i4 - i2) as i64 * (i10 - i3) as i64 / (i5 - i3) as i64) as i32;
            if !tile_walkable(g, i11 >> 12, i10 >> 12) {
                i4 = i11;
                i5 = i10;
                z3 = true;
                break;
            }
            i8 = i10;
            i9 = 4096;
        }
    }
    if i5 - i3 < 0 {
        let mut i12 = i3 - (i3 % 4096);
        let mut i13 = 1;
        loop {
            let i14 = i12 - i13;
            if i14 <= i5 {
                break;
            }
            let i15 = i2 + ((i4 - i2) as i64 * (i14 - i3) as i64 / (i5 - i3) as i64) as i32;
            if !tile_walkable(g, i15 >> 12, i14 >> 12) {
                i4 = i15;
                i5 = i14;
                z3 = true;
                break;
            }
            i12 = i14;
            i13 = 4096;
        }
    }
    if i4 - i2 > 0 {
        let mut i16 = i2;
        let mut i17 = 4096 - (i2 % 4096);
        loop {
            let i18 = i16 + i17;
            if i18 >= i4 {
                break;
            }
            let i19 = i3 + ((i5 - i3) as i64 * (i18 - i2) as i64 / (i4 - i2) as i64) as i32;
            if !tile_walkable(g, i18 >> 12, i19 >> 12) {
                i4 = i18;
                i5 = i19;
                z3 = true;
                break;
            }
            i16 = i18;
            i17 = 4096;
        }
    }
    if i4 - i2 < 0 {
        let mut i20 = i2 - (i2 % 4096);
        let mut i21 = 1;
        loop {
            let i22 = i20 - i21;
            if i22 <= i4 {
                break;
            }
            let i23 = i3 + ((i5 - i3) as i64 * (i22 - i2) as i64 / (i4 - i2) as i64) as i32;
            if !tile_walkable(g, i22 >> 12, i23 >> 12) {
                i4 = i22;
                i5 = i23;
                z3 = true;
                break;
            }
            i20 = i22;
            i21 = 4096;
        }
    }
    let mut f = [0i32; 4];
    if i2 < i4 {
        f[0] = i2;
        f[2] = i4;
    } else {
        f[0] = i4;
        f[2] = i2;
    }
    if i3 < i5 {
        f[1] = i3;
        f[3] = i5;
    } else {
        f[1] = i5;
        f[3] = i3;
    }
    let mut ia = scan_entities(g, &f, i6);
    out[0] = i4;
    out[1] = i5;
    while ia != -1 {
        let er = g.world.entities[ia as usize];
        let row = entity_row(g, er).clone();
        if (row[3] & 32768) != 0 {
            ia = ((row[1] & MASK_HI) >> 16) as i16 as i32;
        } else if !z2 || (row[3] & 4096) == 0 || g.canvas.def_w[row[4] as usize][5] == 0 {
            let fb = entity_bbox(g, &row);
            let (ox, oy) = (out[0], out[1]);
            if segment_clip(i2, i3, ox, oy, &fb, out) {
                z4 = true;
                i7 = ia;
            }
            ia = ((row[1] & MASK_HI) >> 16) as i16 as i32;
        } else {
            ia = ((row[1] & MASK_HI) >> 16) as i16 as i32;
        }
    }
    if !z3 && !z4 {
        return -2;
    }
    if z3 {
        return -1;
    }
    i7
}

/// `c.m57a:(I)I` — `iabs`, the AI's integer absolute value (`i2 > 0 ? i2 : -i2`).
/// `wrapping_neg` for the `i32::MIN` edge (Java `-i2` wraps); the movement deltas that
/// reach it are bounded. Also the `m57a` in [`crate::canvas::update_camera`] (`c.k`).
pub(crate) fn iabs(i2: i32) -> i32 {
    if i2 > 0 {
        i2
    } else {
        i2.wrapping_neg()
    }
}

/// `c.m87b:(II)I` — `facing`, the four-way facing index for a move delta `(i2, i3)`:
/// the dominant axis picks east/west (`1`/`3`) or north/south (`2`/`0`).
fn facing(i2: i32, i3: i32) -> i32 {
    if iabs(i2) >= iabs(i3) {
        if i2 < 0 {
            3
        } else {
            1
        }
    } else if i3 < 0 {
        0
    } else {
        2
    }
}

/// `c.r:([I)I` — `vec_magnitude`, the length of a fixed-point vector via [`msqrt`]
/// (`c.m58g`). A vector longer than 2 components forwards to the 3-D overload
/// ([`vec_magnitude_3d`], `c.t` — the retail mutual recursion, kept so the pair
/// stays structurally faithful; every live caller passes length 2). The squared
/// sum is a `long`; when it overflows `int` the value is pre-scaled `>> 8` and the
/// root re-scaled `<< 4` (`z2`), exactly as Java. R8: the `i32` narrowings and
/// `<<`/`>>` are faithful (`wrapping_shl` for the re-scale).
pub(crate) fn vec_magnitude(g: &Game, v: &[i32]) -> i32 {
    if v.len() > 2 {
        return vec_magnitude_3d(g, v);
    }
    let j2 = v[0] as i64;
    let j3 = v[1] as i64;
    let j4 = j2 * j2 + j3 * j3;
    let mut i2 = j4 as i32;
    let mut z2 = false;
    if j4 != i2 as i64 {
        i2 = ((j4 + 128) >> 8) as i32;
        z2 = true;
    }
    let mut m = msqrt(g, i2);
    if z2 {
        m = m.wrapping_shl(4);
    }
    m
}

/// `c.t:([I)I` — `vec_magnitude_3d`, the 3-D companion of [`vec_magnitude`]
/// (G-33: the ledger had this pair misnamed `entity_tile_y`). A vector of 2 or
/// fewer components forwards back to `c.r`; otherwise the three-square sum with
/// the `>> 10` overflow pre-scale and `<< 5` root re-scale. Reached (structurally)
/// only through `vec_magnitude`'s length branch — retail links the pair the same
/// way, and no live vector exceeds length 2.
pub(crate) fn vec_magnitude_3d(g: &Game, v: &[i32]) -> i32 {
    if v.len() <= 2 {
        return vec_magnitude(g, v);
    }
    let j2 = v[0] as i64;
    let j3 = v[1] as i64;
    let j4 = v[2] as i64;
    let j5 = j2 * j2 + j3 * j3 + j4 * j4;
    let mut i2 = j5 as i32;
    let mut z2 = false;
    if j5 != i2 as i64 {
        i2 = ((j5 + 512) >> 10) as i32;
        z2 = true;
    }
    let mut m = msqrt(g, i2);
    if z2 {
        m = m.wrapping_shl(5);
    }
    m
}

/// `c.m56a:([I[I)V` — `normalize_vec`: the unit vector of `v` scaled by 256
/// (`(component << 8) / magnitude`), or the zero vector when the magnitude is 0.
/// R8: `java_div` by the non-negative magnitude (guarded `!= 0`, so never traps).
fn normalize_vec(g: &Game, v: [i32; 2]) -> [i32; 2] {
    let r = vec_magnitude(g, &v);
    if r != 0 {
        [
            gothic_jvm::java_div(v[0].wrapping_shl(8), r).unwrap(),
            gothic_jvm::java_div(v[1].wrapping_shl(8), r).unwrap(),
        ]
    } else {
        [0, 0]
    }
}

/// `c.a:([II[I)V` — `normalize_step`: the delta `v` clamped to a step of length `mag`
/// (`normalize_vec(v) * mag >> 8`). R8: `wrapping_mul` then arithmetic `>> 8`.
pub(crate) fn normalize_step(g: &Game, v: [i32; 2], mag: i32) -> [i32; 2] {
    let n = normalize_vec(g, v);
    [n[0].wrapping_mul(mag) >> 8, n[1].wrapping_mul(mag) >> 8]
}

// `c.p:([I)I` (`anim_frame`/`model_ip`) and `c.m95f`/`c.f:([II)V` (`set_anim`) have their
// single owner in [`crate::model`] (increment 21/22) — the composed-model animation state.
// The NPC pursue path ([`move_toward_target`]) calls [`crate::model::set_anim`] directly
// (R4: one owner, not an unsynchronized world.rs mirror). The earlier world.rs placeholders
// were retired here when the real model set_anim landed.

/// `c.a:(IIIIZZ)Z` — `can_occupy_tile`: may creature `i2` occupy the double-resolution
/// occupancy tile `(i4, i5)`? A tile is free unless out of the `dim*2` grid or carrying a
/// wall/blocker occupancy value (`0x8000`/`0x4000` in bits 14-15 of the `c.S` render/
/// collision grid). With `z2` it also sweeps the creature's def bbox footprint (each cell
/// via a `z2 = false` recursion). The `z3` blocker-priority tail (comparing the resident
/// entity's `col 24` order) is faithful but only reached with `z3 = true`; the NPC move
/// calls it `z3 = false`, so a walkable tile with a clear footprint returns `true`.
///
/// The Java `a.c(q[i2], a.q)` scratch write is evaluated through [`entity_point`]
/// (its returned point is discarded because the shared scratch is not read here).
/// R8: `occupancy_index` is the faithful `i5*dim0*2*3 + i4*3 + 2`; the
/// bbox spans use `>> 11`; the resident-entity byte reads sign-extend (`as i8`).
pub(crate) fn can_occupy_tile(
    g: &mut Game,
    i2: usize,
    i3: i32,
    i4: i32,
    i5: i32,
    z2: bool,
    z3: bool,
) -> bool {
    let dim0 = g.world.dim0; // a.r
    let dim1 = g.world.dim1; // a.F
    if i4 < 0 || i5 < 0 || i5 >= dim1.wrapping_mul(2) || i4 >= dim0.wrapping_mul(2) {
        return false;
    }
    let occ = g.canvas.tile_render[occupancy_index(i5, i4, dim0)] & 49152;
    if occ == 32768 || occ == 16384 {
        return false;
    }
    if z2 {
        let row = g.canvas.npc_entities[i2].clone();
        let _ = entity_point(&row); // a.c(q[i2], a.q), scratch value unused here
        let desc = entity_descriptor(g, &row)
            .expect("can_occupy_tile: a def-linked NPC has a descriptor")
            .clone();
        let bx = (desc[3] & 0xFFFF) as i16 as i32 - (desc[2] & 0xFFFF) as i16 as i32;
        let by =
            ((desc[3] & MASK_HI) >> 16) as i16 as i32 - ((desc[2] & MASK_HI) >> 16) as i16 as i32;
        let i6 = i4 + (bx >> 11);
        let i7 = i5 + (by >> 11);
        let mut i8 = i4;
        while i8 <= i6 {
            let mut i9 = i5;
            while i9 <= i7 {
                if !can_occupy_tile(g, i2, i3, i8, i9, false, z3) {
                    return false;
                }
                i9 += 1;
            }
            i8 += 1;
        }
    }
    let cell = g.canvas.tile_render[occupancy_index(i5, i4, dim0)];
    if !z3 || (((cell & MASK_HI) >> 16) as i16 as i32) < 0 {
        return true;
    }
    let b2 = ((cell >> 16) & 255) as i8 as i32; // (byte)
    let i10 =
        (((cell >> 24) & 255) as i8 as i32).wrapping_sub(g.canvas.npc_entities[b2 as usize][24]);
    b2 == i2 as i32 || i10 < 0 || i10 < i3 || i10 > i3
}

/// The base index of the A* node cell `(col, row)` in the `c.S` grid: `row*dim0*2*3 +
/// col*3`. The three ints at `+0`/`+1`/`+2` hold the node's cost/state/parent (see
/// [`write_node`]).
fn s_node_base(row: i32, col: i32, dim0: i32) -> usize {
    row.wrapping_mul(dim0)
        .wrapping_mul(2)
        .wrapping_mul(3)
        .wrapping_add(col.wrapping_mul(3)) as usize
}

/// A* node f-cost (`S[+0]` low short), g-cost (`S[+0]` high short), and open/closed state
/// (`S[+1]` high short: 0 unseen, 1 open, 2 closed).
fn s_node_f(g: &Game, col: i32, row: i32, dim0: i32) -> i32 {
    (g.canvas.tile_render[s_node_base(row, col, dim0)] & 0xFFFF) as i16 as i32
}
fn s_node_g(g: &Game, col: i32, row: i32, dim0: i32) -> i32 {
    ((g.canvas.tile_render[s_node_base(row, col, dim0)] & MASK_HI) >> 16) as i16 as i32
}
fn s_node_state(g: &Game, col: i32, row: i32, dim0: i32) -> i32 {
    ((g.canvas.tile_render[s_node_base(row, col, dim0) + 1] & MASK_HI) >> 16) as i16 as i32
}

/// `c.a:(IIIIIIII)V` — `write_node`: write an A* node at `(col, row)` — `S[+0]` = `f |
/// g<<16`, `S[+1]` = `h | state<<16` — and its parent `(px, py)` into `S[+2]` bits 0-13
/// (`a.a:(IIII)`). Bounds-guarded exactly as Java.
#[allow(clippy::too_many_arguments)]
fn write_node(
    g: &mut Game,
    col: i32,
    row: i32,
    f: i32,
    gc: i32,
    h: i32,
    state: i32,
    px: i32,
    py: i32,
) {
    let dim0 = g.world.dim0;
    let dim1 = g.world.dim1;
    if col < 0 || row < 0 || row >= dim1.wrapping_mul(2) || col >= dim0.wrapping_mul(2) {
        return;
    }
    let b0 = s_node_base(row, col, dim0);
    g.canvas.tile_render[b0] = (g.canvas.tile_render[b0] & MASK_HI) | ((f as i16 as i32) & 0xFFFF);
    g.canvas.tile_render[b0] =
        (g.canvas.tile_render[b0] & 0xFFFF) | (((gc as i16 as i32) << 16) & MASK_HI);
    g.canvas.tile_render[b0 + 1] =
        (g.canvas.tile_render[b0 + 1] & MASK_HI) | ((h as i16 as i32) & 0xFFFF);
    g.canvas.tile_render[b0 + 1] =
        (g.canvas.tile_render[b0 + 1] & 0xFFFF) | (((state as i16 as i32) << 16) & MASK_HI);
    // a.a(col, row, px, py): parent pointer into S[+2] bits 0-13.
    let b2 = b0 + 2;
    g.canvas.tile_render[b2] &= -16384;
    g.canvas.tile_render[b2] |= ((px & 127) | ((py & 127) << 7)) & 16383;
}

/// `c.e:(III)V` — `mark_node`: set the A* node state (`S[+1]` high short) at `(col, row)`.
/// Bounds-guarded.
fn mark_node(g: &mut Game, col: i32, row: i32, state: i32) {
    let dim0 = g.world.dim0;
    let dim1 = g.world.dim1;
    if col < 0 || row < 0 || row >= dim1.wrapping_mul(2) || col >= dim0.wrapping_mul(2) {
        return;
    }
    let b1 = s_node_base(row, col, dim0) + 1;
    g.canvas.tile_render[b1] &= 0xFFFF;
    g.canvas.tile_render[b1] |= ((state as i16 as i32) << 16) & MASK_HI;
}

/// `a.b:(II)I` — `node_parent`: decode the parent tile packed in `S[+2]` bits 0-13.
fn node_parent(g: &Game, col: i32, row: i32, dim0: i32) -> i32 {
    let v = g.canvas.tile_render[s_node_base(row, col, dim0) + 2];
    (((v & 127) as i16 as i32) & 0xFFFF) | ((((v >> 7) & 127) as i16 as i32) << 16 & MASK_HI)
}

/// `c.m79f:(I)Z` — `flee_reposition`: when a linked creature's target tile is blocked,
/// scan the tiles within its attack range (`col 29`) around the target's combat tile for
/// the NEAREST reachable one ([`can_occupy_tile`]), and store it as the new `col 22`
/// waypoint. Returns whether a reposition tile was found. Reads the linked target entity
/// `a.d[link]` (the [`World::entities`] list). Faithful to `c.m79f` (jadx 11757); the
/// scratch vectors are locals (D6). R8: the range compare widens to `i64` ([`dist_sq`]).
pub(crate) fn m79f(g: &mut Game, i2: usize) -> bool {
    let s2 = (g.canvas.npc_entities[i2][20] & 0xFFFF) as i16 as i32; // link id
    let i5 = g.canvas.npc_entities[i2][29]; // attack range
    let i6 = i5 >> 11;
    let i7 = i5.wrapping_mul(i5);
    let mut i8 = -1i32;
    let mut j2 = -1i64;
    if s2 >= 0 {
        let target = entity_row(g, g.world.entities[s2 as usize]).clone(); // a.d[s2]
        let ib = entity_combat_tile(g, &g.canvas.npc_entities[i2].clone());
        let ib2 = entity_combat_tile(g, &target);
        let f170v = [
            ((ib & 0xFFFF) as i16 as i32) << 11,
            (((ib & MASK_HI) >> 16) as i16 as i32) << 11,
        ];
        let (i3, i4) = if (target[3] & 16) != 0 {
            (1, 1)
        } else {
            let desc = entity_descriptor(g, &target)
                .expect("m79f: the linked target has a descriptor")
                .clone();
            (
                ((desc[3] & 0xFFFF) as i16 as i32 - (desc[2] & 0xFFFF) as i16 as i32) >> 11,
                (((desc[3] & MASK_HI) >> 16) as i16 as i32
                    - ((desc[2] & MASK_HI) >> 16) as i16 as i32)
                    >> 11,
            )
        };
        let f172q = [
            ((ib2 & 0xFFFF) as i16 as i32) << 11,
            (((ib2 & MASK_HI) >> 16) as i16 as i32) << 11,
        ];
        let bx = (ib2 & 0xFFFF) as i16 as i32;
        let by = ((ib2 & MASK_HI) >> 16) as i16 as i32;
        let mut i9 = -i6;
        while i9 <= i6 + i3 {
            let mut i10 = -i6;
            while i10 <= i6 + i4 {
                if i10 != 0 || i9 != 0 {
                    let i11 = bx + i9;
                    let i12 = by + i10;
                    let f171y = [i11 << 11, i12 << 11];
                    let ja = dist_sq(&f171y, &f170v);
                    if dist_sq(&f171y, &f172q) <= i7 as i64
                        && can_occupy_tile(g, i2, 1, i11, i12, true, false)
                        && (ja < j2 || j2 == -1)
                    {
                        i8 = ((i11 as i16 as i32) & 0xFFFF)
                            | (((i12 as i16 as i32) << 16) & MASK_HI);
                        j2 = ja;
                    }
                }
                i10 += 1;
            }
            i9 += 1;
        }
    }
    if i8 < 0 {
        return false;
    }
    g.canvas.npc_entities[i2][22] = i8;
    true
}

/// `c.m80g:(I)Z` — `pathfind_divert`, the A* detour `move_toward_target` falls back to
/// when the straight line to the target is clipped (or a far step lands on a blocked
/// tile). Clears the per-node A* state over `c.S`, re-stamps the mover (and, for a
/// player-linked creature, the player), then runs a Manhattan-heuristic A* open/closed
/// search from the mover's combat tile to the (col 22) target tile over the walkable
/// occupancy grid ([`can_occupy_tile`]), expanding 8-neighbours ([`write_node`]) and
/// closing the min-f open node ([`mark_node`]) each pass. **Clean exits (ported):** the
/// target tile blocked with no link (`col20 < 0`) → clear `col 22`; blocked-but-linked →
/// [`m79f`] reposition (its failure unstamps + clears `col 20`/`col 22`); already at the
/// target; and A* exhaustion / the 250-pass cap → set the flee flags (`col13`: clear
/// `0x100`, set `0x200`; `col30 = 20`), unstamp, and give up. All return `false`, leaving
/// the mover put. **Boundaries (increment 17):** the give-up trigger 14 (`c.a(14,…)`) and
/// the SUCCESS path-commit (`m81b` + the `f123b` patrol-path build, which turns the
/// creature into a `col13 & 64` patrol follower).
///
/// R8: `Math.abs` is `wrapping_abs`; `i9 / 6` is a non-negative division (`java_div` not
/// needed); the node cost/state/parent narrow through signed shorts; the grid indices are
/// the faithful `row*dim0*2*3 + col*3 + n`.
fn m80g(g: &mut Game, i2: usize, clock: &dyn gothic_jvm::Clock) -> bool {
    let dim0 = g.world.dim0; // a.r
    let dim1 = g.world.dim1; // a.F
                             // Clear the per-node A* working state (S[+1] high half) across the double-res grid.
    let mut i3 = 0i32;
    while i3 < dim1.wrapping_mul(2) {
        let mut i4 = 0i32;
        while i4 < dim0.wrapping_mul(2) {
            let idx = s_node_base(i3, i4, dim0) + 1;
            g.canvas.tile_render[idx] &= 0xFFFF; // & 65535 (the `| 0` is a no-op)
            i4 += 1;
        }
        i3 += 1;
    }
    register_in_occupancy_grid(
        g,
        EntityRef {
            src: EntitySource::Npc,
            row: i2,
        },
        true,
    ); // b(q[i2], true)
    if ((g.canvas.npc_entities[i2][20] & 0xFFFF) as i16 as i32) == 0 {
        register_in_occupancy_grid(g, PLAYER, true); // b(w, true)
    }
    let ib = entity_combat_tile(g, &g.canvas.npc_entities[i2].clone()); // b(q[i2])
    let mut i7 = (ib & 0xFFFF) as i16 as i32;
    let mut i8 = ((ib & MASK_HI) >> 16) as i16 as i32;
    let mut s2 = (g.canvas.npc_entities[i2][22] & 0xFFFF) as i16 as i32;
    let mut s3 = ((g.canvas.npc_entities[i2][22] & MASK_HI) >> 16) as i16 as i32;
    if !can_occupy_tile(g, i2, 1, s2, s3, true, false) {
        if ((g.canvas.npc_entities[i2][20] & 0xFFFF) as i16 as i32) < 0 {
            // No AI link — give up on the (unreachable) waypoint.
            if (g.canvas.npc_entities[i2][13] & 0x10000) != 0 {
                g.canvas.npc_entities[i2][13] &= !0x10000;
                g.canvas.npc_entities[i2][13] &= !0x20000;
                // RETIRED collapse (batch 5): c.a(14, n, s/2, n9/2, 0, false).
                let _ = crate::canvas::dispatch_trigger(
                    g,
                    14,
                    i2 as i32,
                    s2 / 2,
                    s3 / 2,
                    0,
                    false,
                    clock,
                );
            }
            g.canvas.npc_entities[i2][22] = -1;
            return false;
        }
        // A *linked* creature whose target tile is blocked repositions via m79f.
        if !m79f(g, i2) {
            register_in_occupancy_grid(
                g,
                EntityRef {
                    src: EntitySource::Npc,
                    row: i2,
                },
                false,
            ); // b(q[i2], false)
            register_in_occupancy_grid(g, PLAYER, false); // b(w, false)
            g.canvas.npc_entities[i2][22] = -1;
            g.canvas.npc_entities[i2][20] = -1;
            return false;
        }
        s2 = (g.canvas.npc_entities[i2][22] & 0xFFFF) as i16 as i32;
        s3 = ((g.canvas.npc_entities[i2][22] & MASK_HI) >> 16) as i16 as i32;
    }
    let mut i9 = 0i32;
    let i_abs =
        (s2.wrapping_sub(i7).wrapping_abs() + s3.wrapping_sub(i8).wrapping_abs()).wrapping_mul(10);
    let mut i10 = dim0;
    let mut i11 = dim1;
    let mut i12 = -1i32;
    let mut i13 = -1i32;
    let mut z2 = false;
    write_node(g, i7, i8, i_abs, 0, i_abs, 2, -1, -1); // a(i7, i8, 0+iAbs, 0, iAbs, 2, -1, -1)
    if i7 == s2 && i8 == s3 {
        if (g.canvas.npc_entities[i2][13] & 0x10000) != 0 {
            g.canvas.npc_entities[i2][13] &= !0x10000;
            g.canvas.npc_entities[i2][13] &= !0x20000;
            // RETIRED collapse (batch 5).
            let _ =
                crate::canvas::dispatch_trigger(g, 14, i2 as i32, s2 / 2, s3 / 2, 0, false, clock);
        }
        g.canvas.npc_entities[i2][22] = -1;
        return false;
    }
    let mut i14 = 0i32;
    while !z2 {
        let mut i15 = -1i32;
        while i15 < 2 {
            let mut i16 = -1i32;
            while i16 < 2 {
                let i17 = i7 + i15;
                let i18 = i8 + i16;
                if can_occupy_tile(g, i2, (i9 / 6) + 1, i17, i18, true, true)
                    && s_node_state(g, i17, i18, dim0) != 2
                {
                    i9 = if i15 == 0 || i16 == 0 {
                        s_node_g(g, i7, i8, dim0) + 5
                    } else {
                        s_node_g(g, i7, i8, dim0) + 7
                    };
                    if s_node_state(g, i17, i18, dim0) != 1 || i9 <= s_node_g(g, i17, i18, dim0) {
                        let i_abs2 = (s2.wrapping_sub(i17).wrapping_abs()
                            + s3.wrapping_sub(i18).wrapping_abs())
                        .wrapping_mul(10);
                        let i19 = i9 + i_abs2;
                        if i17 < i10 {
                            i10 = i17;
                        } else if i17 > i12 {
                            i12 = i17;
                        }
                        if i18 < i11 {
                            i11 = i18;
                        } else if i18 > i13 {
                            i13 = i18;
                        }
                        write_node(g, i17, i18, i19, i9, i_abs2, 1, i7, i8);
                    }
                }
                i16 += 1;
            }
            i15 += 1;
        }
        let mut s4 = -1i32;
        let mut i20 = i10;
        while i20 <= i12 {
            let mut i21 = i11;
            while i21 <= i13 {
                if s_node_state(g, i20, i21, dim0) == 1
                    && (s4 > s_node_f(g, i20, i21, dim0) || s4 < 0)
                {
                    s4 = s_node_f(g, i20, i21, dim0);
                    i7 = i20;
                    i8 = i21;
                }
                i21 += 1;
            }
            i20 += 1;
        }
        if s4 == -1 || i14 > 250 {
            g.canvas.npc_entities[i2][13] &= -257; // clear 0x100
            g.canvas.npc_entities[i2][13] |= 512; // set 0x200
            g.canvas.npc_entities[i2][30] = 20;
            register_in_occupancy_grid(
                g,
                EntityRef {
                    src: EntitySource::Npc,
                    row: i2,
                },
                false,
            );
            register_in_occupancy_grid(g, PLAYER, false);
            if (g.canvas.npc_entities[i2][13] & 0x10000) == 0 {
                return false;
            }
            g.canvas.npc_entities[i2][13] &= !0x10000;
            g.canvas.npc_entities[i2][13] &= !0x20000;
            // RETIRED collapse (batch 5).
            let _ =
                crate::canvas::dispatch_trigger(g, 14, i2 as i32, s2 / 2, s3 / 2, 0, false, clock);
            return false;
        }
        mark_node(g, i7, i8, 2); // e(i7, i8, 2) — close the picked node
        if i7 == s2 && i8 == s3 {
            z2 = true;
        }
        i14 += 1;
    }
    // SUCCESS (the RETIRED batch-5 materialization): count the node_parent back-trace,
    // (re)allocate the f123b waypoint row (creature_aux[i2], empty = the Java null),
    // then walk it again writing each waypoint (packed lo/hi) and stamping the
    // footprint cells' owner byte (bits 16..23 = i2) and waypoint index (bits 24..31),
    // set the walk phase (col24 = 0) and the follower flag (col13 |= 0x40), seed col22
    // from waypoint 0 when unset, and unlink the mover's occupancy.
    let mut i22 = 0i32;
    let mut i23 = 0i32; // the back-trace length (n2)
    {
        let mut cx = i7;
        let mut cy = i8;
        while i22 < 0x7F007F {
            i22 = node_parent(g, cx, cy, dim0);
            cx = (i22 & 0xFFFF) as i16 as i32;
            cy = ((i22 & MASK_HI) >> 16) as i16 as i32;
            i23 += 1;
        }
    }
    let _ = i9;
    commit_patrol_path(g, i2 as i32); // c.b(n) — clear the previous stamps
    if g.canvas.creature_aux[i2].is_empty() || g.canvas.creature_aux[i2].len() as i32 != i23 - 1 {
        if i23 > 1 {
            g.canvas.creature_aux[i2] = vec![0i32; (i23 - 1) as usize]; // b[n] = new int[n2-1]
        } else {
            // Already at the target: unlink, fire the arrival trigger, drop the order.
            register_in_occupancy_grid(
                g,
                EntityRef {
                    src: EntitySource::Npc,
                    row: i2,
                },
                false,
            );
            register_in_occupancy_grid(g, PLAYER, false);
            if (g.canvas.npc_entities[i2][13] & 0x10000) != 0 {
                g.canvas.npc_entities[i2][13] &= !0x10000;
                g.canvas.npc_entities[i2][13] &= !0x20000;
                let _ = crate::canvas::dispatch_trigger(
                    g,
                    14,
                    i2 as i32,
                    s2 / 2,
                    s3 / 2,
                    0,
                    false,
                    clock,
                );
            }
            g.canvas.npc_entities[i2][22] = -1;
            return false;
        }
    }
    let mut cx = s2;
    let mut cy = s3;
    let q1 = entity_descriptor(g, &g.canvas.npc_entities[i2].clone())
        .expect("m80g: a pathing creature has a def row (Java NPE)")
        .clone();
    let i20 = (((q1[3] & 0xFFFF) as i16 as i32) - ((q1[2] & 0xFFFF) as i16 as i32)) >> 11;
    let i21 = ((((q1[3] & MASK_HI) >> 16) as i16 as i32)
        - (((q1[2] & MASK_HI) >> 16) as i16 as i32))
        >> 11;
    let mut n2 = i23;
    while n2 > 1 {
        g.canvas.creature_aux[i2][(n2 - 2) as usize] =
            ((cx as i16 as i32) & 0xFFFF) | (gothic_jvm::ishl(cy as i16 as i32, 16) & MASK_HI); // b[n][n2-2] = pack(n4, n8)
        let mut iy = cy;
        while iy <= cy + i21 {
            let mut ix = cx;
            while ix <= cx + i20 {
                let idx = (iy * dim0 * 2 * 3 + ix * 3 + 2) as usize;
                g.canvas.tile_render[idx] &= 0xFF00FFFFu32 as i32;
                g.canvas.tile_render[idx] |= gothic_jvm::ishl(i2 as i8 as i32, 16) & 0xFF0000; // owner byte
                g.canvas.tile_render[idx] &= 0xFFFFFF;
                g.canvas.tile_render[idx] |=
                    gothic_jvm::ishl((n2 - 2) as i8 as i32, 24) & (0xFF000000u32 as i32); // index byte
                ix += 1;
            }
            iy += 1;
        }
        let step = node_parent(g, cx, cy, dim0); // a.b(n4, n8)
        cx = (step & 0xFFFF) as i16 as i32;
        cy = ((step & MASK_HI) >> 16) as i16 as i32;
        n2 -= 1;
    }
    g.canvas.npc_entities[i2][24] = 0; // the walk phase
    g.canvas.npc_entities[i2][13] |= 0x40; // the follower flag
    if g.canvas.npc_entities[i2][22] == -1 {
        g.canvas.npc_entities[i2][22] = g.canvas.creature_aux[i2][0]; // col22 = b[n][0]
    }
    register_in_occupancy_grid(
        g,
        EntityRef {
            src: EntitySource::Npc,
            row: i2,
        },
        false,
    ); // b(q[n], false)
    true
}

/// `c.m77e:(I)V` (`c.e:(I)V` = `move_toward_target`) — move NPC `i2` toward its target:
/// the `col 22` waypoint centre (double-resolution tile → fixed point, `<<11`), or — for
/// a patrol follower (`col13 & 64`, batch 5) — the `col 24` waypoint of its
/// `creature_aux` row (`f123b`, built by [`m80g`]) offset back by the descriptor anchor.
/// A non-follower whose straight line is clipped ([`los_clear`] mask 4128) diverts to the
/// `m80g` A* re-path; a follower skips the los gate. Then the [`dist_sq`] near/far split
/// over the def speed (`desc[9]`):
///
/// * **NEAR** (within one step): the direct [`move_entity`]. A patrol follower then
///   clears its footprint stamps at the current tile, steps `col 24`, and either walks
///   out the path (drop the flag, [`commit_patrol_path`], the col0-args arrival trigger
///   14) or checks the next waypoint ([`can_occupy_tile`]), re-pathing via `m80g` when
///   blocked. A plain mover clears `col 22` and fires the trigger-14 arrival for a
///   scripted (0x10000) order — the args are the SINGLE-res `col 0` halves.
/// * **FAR**: a single speed-length step along the [`normalize_step`] delta — unlink,
///   advance `col4`/`col5`, update `col0`, gate the new tile on [`can_occupy_tile`],
///   then re-[`link_entity`], latch the [`facing`] into `col 27`, and [`set_anim`] the
///   walk frame. On a blocked step it REVERTS, unstamps its occupancy
///   ([`register_in_occupancy_grid`] — G-22: the bytecode wire is `c.b:([IZ)V`, not the
///   same-letter `c.b:(IZ)V` acquire_target), re-links, idles the anim, and diverts to
///   `m80g`.
///
/// R8: `i12*i12` is an `int` product (wrap) widened for the `long` compare; the far step
/// is `wrapping_add`/`wrapping_sub` of the clamped `normalize_step`. Reached from
/// [`crate::npc::dispatch_entity_behavior`] under the real move gate `z9 &&
/// (col13 & 0x200) == 0`.
pub(crate) fn move_toward_target(g: &mut Game, i2: usize, clock: &dyn gothic_jvm::Clock) {
    let er = EntityRef {
        src: EntitySource::Npc,
        row: i2,
    };
    let row = &g.canvas.npc_entities[i2];
    let flag64 = (row[13] & 64) != 0;
    let mut i3 = (((row[22] & 0xFFFF) as i16 as i32) << 11) + 2048;
    let mut i4 = ((((row[22] & MASK_HI) >> 16) as i16 as i32) << 11) + 2048;
    let desc = entity_descriptor(g, &g.canvas.npc_entities[i2].clone())
        .expect("move_toward_target: a def-linked NPC has a descriptor (Java NPEs otherwise)")
        .clone();
    if flag64 {
        // The patrol-path target: the col-24 waypoint of the creature_aux row (f123b,
        // built by m80g), offset back by the descriptor's sprite anchor (desc[2]).
        // RETIRED boundary (batch 5): creature_aux is modeled.
        let n3 = g.canvas.npc_entities[i2][24] as usize;
        let wp = g.canvas.creature_aux[i2][n3];
        i3 = ((wp & 0xFFFF) as i16 as i32) << 11;
        i4 = (((wp & MASK_HI) >> 16) as i16 as i32) << 11;
        i3 -= (desc[2] & 0xFFFF) as i16 as i32;
        i4 -= ((desc[2] & MASK_HI) >> 16) as i16 as i32;
    }
    let row = &g.canvas.npc_entities[i2];
    let i8 = row[4];
    let i9 = row[5];
    let i10 = i3;
    let i11 = i4;
    // The pathfinding gate: a clipped line to the target diverts to `c.m80g`.
    // A patrol follower (col13 & 0x40) SKIPS the los gate — it walks its path.
    let mut f173e = [0i32; 2];
    if (g.canvas.npc_entities[i2][13] & 64) == 0
        && los_clear_default(g, i8, i9, i10, i11, 4128, &mut f173e) != -2
    {
        m80g(g, i2, clock);
        return;
    }
    // i12 = iArrA[9] — the creature-def speed (the descriptor read above).
    let i12 = desc[9];
    // f170v = current pos; f171y = delta to target; f172q = target pos.
    let f170v = [i8, i9];
    let f171y = [i10.wrapping_sub(i8), i11.wrapping_sub(i9)];
    let f172q = [i10, i11];
    if dist_sq(&f170v, &f172q) > i12.wrapping_mul(i12) as i64 {
        // FAR: the target is more than one step away — take a single speed-length step
        // along the (normalized) delta, then face + animate. (Non-patrol path; the
        // `col13 & 64` patrol branch already diverted to a boundary above.)
        if (g.canvas.npc_entities[i2][3] & 2) != 0 {
            unlink_entity(g, er); // a.m34b — unlink before the position moves
        }
        let step = normalize_step(g, f171y, i12); // a(f171y, i12, f172q)
        g.canvas.npc_entities[i2][4] = g.canvas.npc_entities[i2][4].wrapping_add(step[0]);
        g.canvas.npc_entities[i2][5] = g.canvas.npc_entities[i2][5].wrapping_add(step[1]);
        let ib = entity_combat_tile(g, &g.canvas.npc_entities[i2].clone()); // b(q[i2])
        let s2 = (ib & 0xFFFF) as i16 as i32;
        let s3 = ((ib & MASK_HI) >> 16) as i16 as i32;
        g.canvas.npc_entities[i2][0] = pack_lo_hi(
            g.canvas.npc_entities[i2][4] >> 12,
            g.canvas.npc_entities[i2][5] >> 12,
        );
        if (g.canvas.npc_entities[i2][13] & 64) == 0
            && !can_occupy_tile(g, i2, 0, s2, s3, true, false)
        {
            // The stepped-onto tile is blocked — REVERT the position, unstamp the
            // occupancy, re-link, idle-animate, then divert to the m80g detour.
            g.canvas.npc_entities[i2][4] = g.canvas.npc_entities[i2][4].wrapping_sub(step[0]);
            g.canvas.npc_entities[i2][5] = g.canvas.npc_entities[i2][5].wrapping_sub(step[1]);
            g.canvas.npc_entities[i2][0] = pack_lo_hi(
                g.canvas.npc_entities[i2][4] >> 12,
                g.canvas.npc_entities[i2][5] >> 12,
            );
            // G-22: the bytecode invokes c.b:([IZ)V (register_in_occupancy_grid) here —
            // the earlier port miswired the same-letter c.b:(IZ)V (acquire_target).
            register_in_occupancy_grid(g, er, false); // b(q[i2], false)
            link_entity(g, er); // a.a(q[i2])
            let dir = (g.canvas.npc_entities[i2][27] & 0xFFFF) as i16 as i32;
            crate::model::set_anim(&mut g.canvas.npc_entities[i2], dir); // m95f(q[i2], 0 + lo16(col27))
            m80g(g, i2, clock);
            return;
        }
        link_entity(g, er); // a.a(q[i2])
        let iface = facing(f171y[0], f171y[1]); // m87b(f171y[0], f171y[1])
                                                // The col-27 facing latch: hi := facing always; lo := facing iff the old hi matched.
        let col27 = g.canvas.npc_entities[i2][27];
        if ((col27 & MASK_HI) >> 16) as i16 as i32 == iface {
            g.canvas.npc_entities[i2][27] = (col27 & MASK_HI) | ((iface as i16 as i32) & 0xFFFF);
        }
        let col27 = g.canvas.npc_entities[i2][27];
        g.canvas.npc_entities[i2][27] =
            (col27 & 0xFFFF) | (((iface as i16 as i32) << 16) & MASK_HI);
        let dir = 4 + (g.canvas.npc_entities[i2][27] & 0xFFFF) as i16 as i32;
        crate::model::set_anim(&mut g.canvas.npc_entities[i2], dir); // m95f(q[i2], 4 + lo16(col27))
        return;
    }
    // NEAR (target within one step): move directly through the collision chain.
    move_entity(g, er, i10, i11, 0);
    if (g.canvas.npc_entities[i2][13] & 64) != 0 {
        // The patrol-follow arrival (RETIRED boundary, batch 5): clear this creature's
        // footprint stamps at the CURRENT tile, step col24, and either finish the path
        // (drop the follower flag, commit, arrival trigger) or head for the next
        // waypoint (re-pathing when it is blocked).
        let dim0 = g.world.dim0;
        let dim1 = g.world.dim1;
        let n9 = ((g.canvas.npc_entities[i2][0] & 0xFFFF) as i16 as i32).wrapping_mul(2);
        let n10 = (((g.canvas.npc_entities[i2][0] & MASK_HI) >> 16) as i16 as i32).wrapping_mul(2);
        let n11 =
            n9 + ((((desc[3] & 0xFFFF) as i16 as i32) - ((desc[2] & 0xFFFF) as i16 as i32)) >> 11);
        let n12 = n10
            + (((((desc[3] & MASK_HI) >> 16) as i16 as i32)
                - (((desc[2] & MASK_HI) >> 16) as i16 as i32))
                >> 11);
        let mut iy = n10;
        while iy <= n12 {
            let mut jx = n9;
            while jx <= n11 {
                // c.a(0, a.F*2, i) / c.a(0, a.r*2, j) bounds + the owner-byte match.
                if (0..dim1.wrapping_mul(2)).contains(&iy)
                    && (0..dim0.wrapping_mul(2)).contains(&jx)
                {
                    let idx = (iy * dim0 * 2 * 3 + jx * 3 + 2) as usize;
                    if ((g.canvas.tile_render[idx] >> 16) & 0xFF) as i8 as i32 == i2 as i32 {
                        g.canvas.tile_render[idx] &= 0xFFFF;
                        g.canvas.tile_render[idx] |= 0xFFFF0000u32 as i32;
                    }
                }
                jx += 1;
            }
            iy += 1;
        }
        g.canvas.npc_entities[i2][24] += 1;
        if g.canvas.npc_entities[i2][24] >= g.canvas.creature_aux[i2].len() as i32 {
            // The path is walked out: drop the waypoint + follower flag, clear the
            // remaining stamps, and fire the arrival trigger for a scripted order.
            g.canvas.npc_entities[i2][22] = -1;
            g.canvas.npc_entities[i2][13] &= !0x40;
            commit_patrol_path(g, i2 as i32); // c.b(n)
            if (g.canvas.npc_entities[i2][13] & 0x10000) == 0 {
                return;
            }
            g.canvas.npc_entities[i2][13] &= !0x10000;
            g.canvas.npc_entities[i2][13] &= !0x20000;
            let t2 = (g.canvas.npc_entities[i2][0] & 0xFFFF) as i16 as i32;
            let t3 = ((g.canvas.npc_entities[i2][0] & MASK_HI) >> 16) as i16 as i32;
            let _ = crate::canvas::dispatch_trigger(g, 14, i2 as i32, t2, t3, 0, false, clock);
            return;
        }
        let wp = g.canvas.creature_aux[i2][g.canvas.npc_entities[i2][24] as usize];
        let w9 = (wp & 0xFFFF) as i16 as i32;
        let w10 = ((wp & MASK_HI) >> 16) as i16 as i32;
        register_in_occupancy_grid(g, er, true); // b(q[i2], true)
        if !can_occupy_tile(g, i2, 1, w9, w10, true, false) {
            // The next waypoint is blocked: re-aim at the path's end and re-path.
            g.canvas.npc_entities[i2][22] =
                g.canvas.creature_aux[i2][g.canvas.creature_aux[i2].len() - 1];
            m80g(g, i2, clock); // c.g(i2)
        }
        register_in_occupancy_grid(g, er, false); // b(q[i2], false)
        return;
    }
    g.canvas.npc_entities[i2][22] = -1;
    if (g.canvas.npc_entities[i2][13] & 0x10000) != 0 {
        // The reached-target trigger for a scripted move order (RETIRED boundary,
        // batch 5): args are the SINGLE-res col0 tile halves.
        g.canvas.npc_entities[i2][13] &= !0x10000;
        g.canvas.npc_entities[i2][13] &= !0x20000;
        let t2 = (g.canvas.npc_entities[i2][0] & 0xFFFF) as i16 as i32;
        let t3 = ((g.canvas.npc_entities[i2][0] & MASK_HI) >> 16) as i16 as i32;
        let _ = crate::canvas::dispatch_trigger(g, 14, i2 as i32, t2, t3, 0, false, clock);
    }
}

/// `c.f:(I)I` — the XP threshold for level `i2` (`i2*i2*60`, or -1 past level 30).
pub(crate) fn level_xp_threshold(i2: i32) -> i32 {
    if i2 >= 30 {
        return -1;
    }
    i2.wrapping_mul(i2).wrapping_mul(60)
}

/// `c.p:([I)I` — an entity's world-object state id (col 6 low half) when it carries
/// the `0x4` def-linked flag and the id is in `0..=17`, else -1.
fn p_field(row: &[i32]) -> i32 {
    if row[3] & 4 != 0 {
        let s2 = (row[6] & 0xFFFF) as i16 as i32;
        if (0..=17).contains(&s2) {
            return s2;
        }
    }
    -1
}

/// `c.a:(IIZZ[I)V` — `apply_stat_delta`. Apply a signed delta `n2` to entity `arr`'s
/// stat `n` (the stat-id → column map is the two flag-setting switches: the creature
/// arm `col3 & 0x20` handles only stat 0; the player arm `col3 & 0x10` maps every stat
/// to its packed `int[]` column, low/high short, and the cap/floor rules). Then the
/// shared apply body updates the target column: `bl` adds to the current value (else
/// sets it), `bl6`/`bl7` pick the low/high packed short (else the whole int), `bl5`
/// caps at the max `n5` (a companion column via `n4`), `bl9` floors at 1, `bl8` also
/// writes the companion. God-mode (`c.v`) makes the player's stat-0 apply a no-op.
/// Pure arithmetic (no deep calls) — the whole method is fully visible (R10). Reached
/// by the player-movement tick's periodic HP regen (`a(1, hpStep, true, false, w)`)
/// and the combat/level-up appliers.
///
/// `arr` is the entity row (Java `nArray`, the player `c.w` or a creature); `god_mode`
/// is `c.v` read at the call site (R4: one owner). Shape all `iand/ior/ishl/ishr/i2s`
/// plus the `iadd` delta.
pub fn apply_stat_delta(n: i32, n2: i32, bl: bool, bl2: bool, arr: &mut [i32], god_mode: bool) {
    let mut n3 = -1i32; // the target column
    let mut n4 = -1i32; // the companion (max/cap) column
    let mut bl3 = false; // companion is the HIGH short (else low)
    let mut bl5 = true; // cap at the companion max
    let mut bl6 = false; // write the target's LOW short
    let mut bl7 = false; // write the target's HIGH short
    let mut bl8 = false; // also write the companion column
    let mut bl9 = false; // floor the result at 1
    let mut bl10 = false; // "current-vs-max" stat: low/high split chosen by bl2

    // if ((nArray[3] & 0x20) != 0) switch (n) { case 0: ... }  — the creature arm.
    if (arr[3] & 0x20) != 0 && n == 0 {
        n3 = 12;
        bl6 = true;
        n4 = 12;
        bl3 = true;
    }
    // if ((nArray[3] & 0x10) != 0) switch (n) { ... }  — the player arm.
    if (arr[3] & 0x10) != 0 {
        match n {
            0 => {
                if god_mode {
                    return; // if (v) return;
                }
                n3 = 12;
                bl6 = true;
                n4 = 12;
                bl3 = true;
            }
            1 => {
                n3 = 13;
                bl6 = true;
                n4 = 13;
                bl3 = true;
            }
            2 => {
                n3 = 12;
                if !bl2 {
                    n4 = 54;
                    bl3 = false;
                    bl5 = false;
                    bl6 = true;
                    bl7 = true;
                    bl8 = true;
                } else {
                    n4 = 12;
                    bl3 = true;
                    bl6 = true;
                    bl8 = true;
                    bl9 = true;
                }
            }
            3 => {
                n3 = 13;
                if !bl2 {
                    n4 = 54;
                    bl3 = true;
                    bl5 = false;
                    bl6 = true;
                    bl7 = true;
                    bl8 = true;
                } else {
                    n4 = 13;
                    bl3 = true;
                    bl6 = true;
                    bl8 = true;
                    bl9 = true;
                }
            }
            4 => {
                n3 = 14;
                bl10 = true;
            }
            5 => {
                n3 = 15;
                bl10 = true;
            }
            22 => n3 = 16,
            24 => n3 = 19,
            6 => n3 = 47,
            23 => n3 = 48,
            7 => n3 = 49,
            8 => n3 = 50,
            9 => {
                n3 = 26;
                bl10 = true;
            }
            16 => n3 = 51,
            12 => {
                n3 = 20;
                bl10 = true;
            }
            13 => {
                n3 = 21;
                bl10 = true;
            }
            14 => {
                n3 = 22;
                bl10 = true;
            }
            15 => {
                n3 = 23;
                bl10 = true;
            }
            18 => {
                n3 = 24;
                bl10 = true;
            }
            17 => {
                n3 = 25;
                bl10 = true;
            }
            10 => n3 = 27,
            11 => n3 = 28,
            19 => n3 = 29,
            20 => {
                n3 = 25;
                bl10 = true;
            }
            21 => n3 = 46,
            25 => n3 = 17,
            _ => {}
        }
    }

    if bl10 {
        if bl2 {
            bl6 = true;
            bl7 = false;
        } else {
            bl6 = true;
            bl7 = true;
        }
    }
    if n3 < 0 {
        return;
    }
    let mut n5 = -1i32;
    if n4 != -1 {
        n5 = if !bl3 {
            (arr[n4 as usize] & 0xFFFF) as i16 as i32
        } else {
            ishr(arr[n4 as usize] & (0xFFFF0000u32 as i32), 16) as i16 as i32
        };
        if bl8 {
            // n5 = bl ? (n5 += n2) : n2;  — the `+=` evaluates to the updated n5.
            n5 = if bl { n5.wrapping_add(n2) } else { n2 };
            if !bl3 {
                arr[n4 as usize] &= 0xFFFF0000u32 as i32;
                arr[n4 as usize] |= (n5 as i16 as i32) & 0xFFFF;
            } else {
                arr[n4 as usize] &= 0xFFFF;
                arr[n4 as usize] |= (n5 as i16 as i32).wrapping_shl(16) & (0xFFFF0000u32 as i32);
            }
        }
    }
    if bl {
        if bl6 {
            let mut n10 = ((arr[n3 as usize] & 0xFFFF) as i16 as i32).wrapping_add(n2);
            if n10 > n5 && n5 >= 0 && bl5 {
                n10 = n5;
            }
            if n10 <= 0 && bl9 {
                n10 = 1;
            }
            arr[n3 as usize] &= 0xFFFF0000u32 as i32;
            arr[n3 as usize] |= (n10 as i16 as i32) & 0xFFFF;
        }
        if bl7 {
            let mut n10 = (ishr(arr[n3 as usize] & (0xFFFF0000u32 as i32), 16) as i16 as i32)
                .wrapping_add(n2);
            if n10 > n5 && n5 >= 0 && bl5 {
                n10 = n5;
            }
            if n10 <= 0 && bl9 {
                n10 = 1;
            }
            arr[n3 as usize] &= 0xFFFF;
            arr[n3 as usize] |= (n10 as i16 as i32).wrapping_shl(16) & (0xFFFF0000u32 as i32);
        }
        if !bl7 && !bl6 {
            let mut n10 = arr[n3 as usize].wrapping_add(n2);
            if n10 > n5 && n5 >= 0 && bl5 {
                n10 = n5;
            }
            if n10 <= 0 && bl9 {
                n10 = 1;
            }
            arr[n3 as usize] = n10;
        }
    } else {
        let mut n15 = n2;
        if n15 > n5 && n5 >= 0 && bl5 {
            n15 = n5;
        }
        if n15 <= 0 && bl9 {
            n15 = 1;
        }
        if bl6 {
            arr[n3 as usize] &= 0xFFFF0000u32 as i32;
            arr[n3 as usize] |= (n15 as i16 as i32) & 0xFFFF;
        }
        if bl7 {
            arr[n3 as usize] &= 0xFFFF;
            arr[n3 as usize] |= (n15 as i16 as i32).wrapping_shl(16) & (0xFFFF0000u32 as i32);
        }
        if !bl7 && !bl6 {
            arr[n3 as usize] = n15;
        }
    }
}

/// `c.Z:()V` — the **player-movement tick**. Consumes the movement-intent flags
/// (`move_intent_up/down/left/right`) `crate::input`'s world case-6 arm set, and
/// steps `player_state` (`c.w`) on the tile grid through [`move_entity`]
/// (`a.a:([III)`), which respects tile-map walkability and the entity grid. Diagonal
/// moves scale the step by [`msqrt`]. The move-intent flags are cleared at the end.
///
/// **This increment ports the movement slice.** The pre-move branches are ported to
/// their guards with their deep bodies recorded as boundaries — the level-clear
/// branch (`(short)w[12] <= 0`), the periodic HP regen (`f102y % 20 == 0`), the
/// level-up (`f(w[18]) <= w[17]`), and the world-object interaction (`p(w) ∈ 8..=11`)
/// — none on the tested walking path. The post-move trigger scans (only when the
/// packed tile `w[0]` changes) and the whole deep tail after the move (combat
/// targeting `m72a`/`m73b`, the walk animation `m95f`, the camera) are boundaries.
/// The move itself (position update + tile/entity collision) is fully ported.
///
/// Takes the injected `clock` (increment 33): the post-move trigger scans call
/// [`crate::canvas::dispatch_trigger`], whose immediate-run (`bl`) path threads the
/// clock into the interpreter. The movement scans pass `bl = false`, so the clock is
/// unused on this path, but the signature must carry it (the Java `c.Z` has no time
/// source of its own; the clock models the transitive `System.currentTimeMillis`).
#[allow(clippy::if_same_then_else)] // the ammo gate's two Java arms share a body
pub fn player_move_tick(g: &mut Game, clock: &dyn Clock) {
    let mut z2 = false; // bl — the player moved this tick
    let mut z3 = false; // bl2 — a melee contact/swing is underway (skip the move + walk anim)
    if g.canvas.player_state[11] == 0 {
        g.canvas.move_intent_walk = false; // f156f
    }
    if (g.canvas.player_state[12] & 0xFFFF) as i16 as i32 <= 0 {
        // The DEATH branch (batch 6): the death pose, then ONCE (the 0x800000 latch)
        // the death trigger burst + sound 30 + the modal/target sweeps; when the
        // death animation completes and fire is pressed, the continue box (the
        // newer save slot picks arm 39/30, no saves arm 1); the intents clear;
        // return. The Nokia DeviceControl vibra under test_context(3) emits the
        // corresponding host operation through the Java-ME device adapter.
        crate::model::set_anim(&mut g.canvas.player_state, 16);
        if (g.canvas.player_state[3] & 0x800000) == 0 {
            let _ = crate::canvas::dispatch_trigger(g, 17, 0, 0, 0, 0, true, clock);
            crate::shell_sound::request_sound(g, 30, clock); // HG.m(30)
            if crate::shell_sound::test_context(g, 3) {
                let _ = g.shell.device_control.start_vibra(50, 1000);
            }
            g.canvas.player_state[3] |= 0x800000;
            g.canvas.player_state[3] |= 0x8000;
            register_in_occupancy_grid(g, PLAYER, true);
            g.canvas.combat_target = -1; // ae
            g.canvas.interaction_target_id = -1; // ai
            g.canvas.pick_object_kind = -1; // b
            g.canvas.pick_object_style = -1; // V
            g.canvas.quickslot_use_open = false; // h (G-26: the ghost hint_flag_h)
            g.canvas.quickslot_assign_open = false; // r
            g.canvas.sim_frozen = false; // s
            for row in 0..g.canvas.table_v.len() {
                if (((g.canvas.table_v[row][6] >> 16) & 0xFF) as i8 as i32) == 0 {
                    g.canvas.table_v[row][6] = -1;
                }
            }
            for row in 0..g.canvas.active_scripts.len() {
                g.canvas.active_scripts[row][0] = 0;
            }
            if g.shell.hud_overlay_active {
                crate::shell_menu::menu_action(g, 11, clock); // HG.q(11)
            }
            let ae2 = g.canvas.combat_target;
            set_target_plate(g, ae2); // c.d(ae)
        }
        if crate::model::advance_model_anim(&g.canvas.models, &mut g.canvas.player_state, false)
            && g.canvas.move_intent_walk
        {
            if crate::shell_serialization::save_slot_openable(g, 2)
                || crate::shell_serialization::save_slot_openable(g, 3)
            {
                let mut arm = 30i32;
                let mut body_id = 312i32;
                if g.canvas.save_time_slot3 >= 0 && g.canvas.save_time_slot2 >= 0 {
                    if g.canvas.save_time_slot3 > g.canvas.save_time_slot2 {
                        arm = 39;
                        body_id = 313;
                    }
                } else if g.canvas.save_time_slot3 >= 0 {
                    arm = 39;
                    body_id = 313;
                }
                crate::canvas::show_message_box_localized(g, body_id, 382, arm, 34);
            } else {
                crate::canvas::show_message_box_localized(g, 390, 382, 1, 34);
            }
        }
        g.canvas.move_intent_up = false;
        g.canvas.move_intent_down = false;
        g.canvas.move_intent_left = false;
        g.canvas.move_intent_right = false;
        g.canvas.move_intent_walk = false;
        g.canvas.move_intent_action = false;
        return;
    }
    if g.canvas.frame_counter % 20 == 0 && !g.canvas.sim_frozen {
        // n2 = (short)((w[13] & 0xFFFF0000) >> 16) * 3 / 100; if (n2 == 0) n2 = 1;
        let max_hp = ishr(g.canvas.player_state[13] & (0xFFFF0000u32 as i32), 16) as i16 as i32;
        let mut n2 = java_div(max_hp.wrapping_mul(3), 100).unwrap();
        if n2 == 0 {
            n2 = 1;
        }
        let god = g.canvas.god_mode; // c.v
        apply_stat_delta(1, n2, true, false, &mut g.canvas.player_state, god); // a(1, n2, true, false, w)
    }
    let i_f = level_xp_threshold(g.canvas.player_state[18]);
    if i_f >= 0 && i_f <= g.canvas.player_state[17] {
        // The LEVEL-UP (batch 6; the particle burst live since the batch-7 arena
        // port): bump the level, sound 7, the c.g burst at the player, and the
        // +10 LP (24) / +10 max-HP-pair (2) grants.
        g.canvas.player_state[18] += 1; // w[18]++
        crate::shell_sound::request_sound(g, 7, clock); // HG.m(7)
        let (px, py) = (g.canvas.player_state[4], g.canvas.player_state[5]);
        let pref = (g.canvas.player_state[2] & 0xFFFF) as i16 as i32;
        crate::canvas::spawn_levelup_effect(g, px, py, pref); // g(w[4], w[5], (short)(w[2]&0xFFFF))
        let god = g.canvas.god_mode;
        apply_stat_delta(24, 10, true, false, &mut g.canvas.player_state, god);
        apply_stat_delta(2, 10, true, false, &mut g.canvas.player_state, god);
    }
    // 4522-4532: the melee CONTACT. `p(w)` is the player's current animation part
    // (`col6` low, valid because the player is a model entity, `col3 & 4`); parts 8..11
    // are the four-facing ATTACK animations. While that swing plays, step it; when it
    // completes, the hit lands on the locked target `q[C]`.
    if matches!(p_field(&g.canvas.player_state), 8..=11) {
        let anim_ended =
            crate::model::advance_model_anim(&g.canvas.models, &mut g.canvas.player_state, true);
        if !anim_ended {
            z3 = true; // bl2: the swing is still animating — skip the move + walk anim
        } else if g.canvas.player_state[45] == -1 {
            // d = (C != -1 && i) ? c.a(w, q[C], c.a()) : 10 — apply the swing to the
            // locked target with the EQUIPPED weapon (batch 7 — the armed boundary
            // retired; the ranged classes stay loud inside the damage fn), else a
            // bare 10-frame cooldown.
            if g.canvas.melee_lock_target != -1 && g.canvas.melee_in_progress {
                let attacker = g.canvas.player_state.clone();
                let target_ref = EntityRef {
                    src: EntitySource::Npc,
                    row: g.canvas.melee_lock_target as usize,
                };
                let weapon = crate::npc::equipped_weapon(g); // c.a()
                g.canvas.attack_cooldown =
                    crate::npc::compute_and_apply_damage(g, &attacker, target_ref, weapon, clock);
            } else {
                g.canvas.attack_cooldown = 10;
            }
            g.canvas.melee_lock_target = -1;
            g.canvas.melee_in_progress = false;
            let ae2 = g.canvas.combat_target;
            set_target_plate(g, ae2); // c.d(ae) — refresh the target plate (batch 6)
        }
    }
    if !z3 && !g.canvas.sim_frozen {
        let d = g.canvas.move_intent_up || g.canvas.move_intent_down;
        let lr = g.canvas.move_intent_left || g.canvas.move_intent_right;
        let step = if d && lr {
            let sp = g.canvas.player_state[52];
            msqrt(g, sp.wrapping_mul(sp) >> 1)
        } else {
            g.canvas.player_state[52]
        };
        let mut i8 = g.canvas.player_state[4];
        let mut i9 = g.canvas.player_state[5];
        if g.canvas.move_intent_up {
            i9 = i9.wrapping_sub(step);
            g.canvas.player_state[30] = 0;
            z2 = true;
        }
        if g.canvas.move_intent_down {
            i9 = i9.wrapping_add(step);
            g.canvas.player_state[30] = 2;
            z2 = true;
        }
        if g.canvas.move_intent_left {
            i8 = i8.wrapping_sub(step);
            g.canvas.player_state[30] = 3;
            z2 = true;
        }
        if g.canvas.move_intent_right {
            i8 = i8.wrapping_add(step);
            g.canvas.player_state[30] = 1;
            z2 = true;
        }
        if z2 {
            g.canvas.walk_anim_counter -= 1;
            if g.canvas.walk_anim_counter <= 0 {
                g.canvas.walk_anim_counter = 4;
            }
            let i10 = g.canvas.player_state[0];
            if move_entity(g, PLAYER, i8, i9, 4128) == -2 {
                g.canvas.player_state[52] =
                    g.canvas.player_state[52].wrapping_add(g.canvas.player_state[16] >> 3);
                if g.canvas.player_state[52] > g.canvas.player_state[16] {
                    g.canvas.player_state[52] = g.canvas.player_state[16];
                }
            } else {
                g.canvas.player_state[52] = g.canvas.player_state[16] >> 1;
            }
            if g.canvas.player_state[0] != i10 {
                // The player crossed a tile: scan the enter/leave/region triggers for
                // the move (new tile `w[0]`, old tile `i10`); `bl = false` arms the
                // matching slots without running the (boundary) interpreter.
                let w0 = g.canvas.player_state[0];
                let (nx, ny) = (
                    (w0 & 0xFFFF) as i16 as i32,
                    ishr(w0 & MASK_HI, 16) as i16 as i32,
                );
                let (ox, oy) = (
                    (i10 & 0xFFFF) as i16 as i32,
                    ishr(i10 & MASK_HI, 16) as i16 as i32,
                );
                let bl4 = crate::canvas::dispatch_trigger(g, 8, nx, ny, ox, oy, false, clock); // a(8,..)
                let bl5 = crate::canvas::dispatch_trigger(g, 13, nx, ny, ox, oy, false, clock); // a(13,..)
                let bl6 = g.canvas.player_state[11] == 0
                    && crate::canvas::dispatch_trigger(g, 18, nx, ny, 0, 0, false, clock); // w[11]==0 && a(18,..)
                if !bl6 {
                    g.canvas.hud_action_id = -1; // Q = -1
                }
                if !bl4 && !bl5 && !bl6 && crate::canvas::overworld_random_encounter(g) {
                    return; // c.e() triggered an encounter (overworld only)
                }
            }
        } else {
            g.canvas.player_state[52] = g.canvas.player_state[16] >> 1;
        }
    }
    // 4588 `if (c.a())` — the AUTO-TARGET arm (batch 7, the D41 collapse RETIRED):
    // the action-key manual cycle, the link validation, the attackability, the
    // nearest-creature auto-acquire under the suppression rules, and the
    // ammo-empty gate (bow 3 needs the w[53] HIGH arrows, crossbow 2 the LOW
    // bolts). The gate off (a utility spell) clears the lock.
    if crate::npc::auto_target_enabled(g) {
        if g.canvas.move_intent_action {
            crate::npc::acquire_action_target(g); // Q()
            let ae2 = g.canvas.combat_target;
            set_target_plate(g, ae2); // d(ae)
        }
        let t = g.canvas.combat_target;
        if !crate::npc::validate_combat_target(g, t) {
            g.canvas.combat_target = -1;
            set_target_plate(g, -1);
        }
        let t = g.canvas.combat_target;
        g.canvas.has_combat_target = crate::npc::target_attackable(g, t); // g = p(ae)
        if (g.canvas.combat_target == -1 && !g.canvas.auto_target_suppressed)
            || (!g.canvas.has_combat_target && g.canvas.move_intent_walk)
        {
            let acquired = crate::npc::acquire_combat_target(g); // b()
            if acquired != -1 {
                if g.canvas.move_intent_walk {
                    g.canvas.auto_target_suppressed = false; // m = false
                }
                g.canvas.combat_target = acquired;
                set_target_plate(g, acquired);
                g.canvas.has_combat_target = true;
            }
        }
        let weapon = crate::npc::equipped_weapon(g);
        let weapon_kind = crate::npc::weapon_class(g, weapon.as_deref()); // l(a())
        if weapon_kind == 3
            && ((g.canvas.player_state[53] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32 <= 0
        {
            g.canvas.has_combat_target = false;
        } else if weapon_kind == 2 && (g.canvas.player_state[53] & 0xFFFF) as i16 as i32 <= 0 {
            g.canvas.has_combat_target = false;
        }
    } else {
        g.canvas.combat_target = -1;
        g.canvas.has_combat_target = false;
        set_target_plate(g, -1);
    }

    // 4618: `--attack_cooldown` (`d`). Fully visible scalar.
    g.canvas.attack_cooldown = g.canvas.attack_cooldown.wrapping_sub(1);
    // 4619-4621: `if (w[45] == -1) s = false;` — no equipped spell clears the sim lock.
    if g.canvas.player_state[45] == -1 {
        g.canvas.sim_frozen = false;
    }
    // 4622-4643: the fire/attack INITIATION (`if (f && d < 0)`). The fire flag `f`
    // (`move_intent_walk`, input action 35) with an elapsed cooldown starts a swing:
    // face the auto-acquired target, set the attack animation (part 8 + facing), lock
    // the target, and hold the cooldown at MAX for the swing (the contact above resets
    // it when the hit lands). The spell/ranged cast (`w[45] >= 0`) is a boundary.
    if g.canvas.move_intent_walk && g.canvas.attack_cooldown < 0 {
        if g.canvas.player_state[45] >= 0 {
            // The SPELL CAST (batch 7 — the boundary retired): c.j(w[45]) arms the
            // cast machine, then the 12+facing pose.
            let sp = g.canvas.player_state[45];
            crate::canvas::cast_spell(g, sp, clock); // c.j(w[45])
            let f = g.canvas.player_state[30];
            crate::model::set_anim(&mut g.canvas.player_state, 12 + f); // m95f(w, 12+w[30])
        } else if g.canvas.combat_target != -1 {
            if g.canvas.has_combat_target {
                let ae = g.canvas.combat_target as usize;
                let n11 = g.canvas.npc_entities[ae][4] - g.canvas.player_state[4];
                let n = g.canvas.npc_entities[ae][5] - g.canvas.player_state[5];
                let facing = crate::npc::direction_from_delta(n11, n);
                g.canvas.player_state[30] = facing;
                crate::model::set_anim(&mut g.canvas.player_state, 8 + facing);
                g.canvas.melee_lock_target = g.canvas.combat_target;
                g.canvas.melee_in_progress = g.canvas.has_combat_target;
                g.canvas.attack_cooldown = i32::MAX;
            }
        } else {
            let facing = g.canvas.player_state[30];
            crate::model::set_anim(&mut g.canvas.player_state, 8 + facing);
            g.canvas.melee_lock_target = -1;
            g.canvas.melee_in_progress = false;
            g.canvas.attack_cooldown = i32::MAX;
        }
        z3 = true; // bl2
    }
    // 4644-4652: the walk/idle ANIMATION slice + the per-tick model advance (guarded by
    // `!bl2`, so a swing tick keeps its attack pose). PORTED — the player counterpart of
    // the NPC trailing `advance_model_anim`: pick the walk (`4 + facing`) or idle
    // (`0 + facing`) part, then step the model's animation stream one tick.
    if !z3 {
        if !g.canvas.sim_frozen {
            let facing = g.canvas.player_state[30];
            let part = if z2 { 4 + facing } else { facing };
            crate::model::set_anim(&mut g.canvas.player_state, part);
        }
        crate::model::advance_model_anim(&g.canvas.models, &mut g.canvas.player_state, true);
    }
    // 4654: `c.X()` — the equipment/anim-page selector over the slot-0 player model.
    crate::model::update_player_pose(g);
    // 4655: `c.c(x, y)` — the 3×3 interaction probe at the player's tile. The
    // collapse is RETIRED (batch 4): probe_interaction is ported, so the tooltip /
    // HUD target refreshes after the move exactly as retail.
    {
        let w0 = g.canvas.player_state[0];
        probe_interaction(
            g,
            (w0 & 0xFFFF) as i16 as i32,
            (ishr(w0 & MASK_HI, 16) as i16) as i32,
        ); // c.c((short)(w[0]&0xFFFF), (short)((w[0]&0xFFFF0000)>>16))
    }
    // 4656-4661: clear the movement-intent flags for the next frame.
    g.canvas.move_intent_up = false;
    g.canvas.move_intent_down = false;
    g.canvas.move_intent_left = false;
    g.canvas.move_intent_right = false;
    g.canvas.move_intent_walk = false;
    g.canvas.move_intent_action = false;
}

/// `a.f:()V` — allocate the entity spatial grid `f59a = new int[dim1][dim0]`, every
/// cell -1 (empty list head). Called by [`build_level`] before [`build_entity_table`].
pub fn alloc_entity_spatial_grid(g: &mut Game) {
    let rows = g.world.dim1.max(0) as usize;
    let cols = g.world.dim0.max(0) as usize;
    g.world.entity_spatial_grid = vec![vec![-1i32; cols]; rows];
}

/// `a.c:(II)V` — `build_level`. The level-build driver: steps the loading-bar
/// percent and runs the `c.*` builders. RUNTIME-LIVE through `build_entity_table`:
/// the render grid `c.S` allocation, the terrain/collision builders that precede
/// `a.o` ([`build_vertical_runs`] `c.V`, [`alloc_camera_tile_buffer`] `c.K`,
/// [`build_table_j`] `c.n`, [`build_table_o`] `c.T`, [`build_table_v`] `c.j`), the
/// entity-grid allocation ([`alloc_entity_spatial_grid`] `a.f`) and the master
/// entity table ([`build_entity_table`] `a.o`) are ported. The tail after `a.o`
/// ([`finish_build_level`] — `c.m71f`/`c.m75e`/`a.l`/… + region track) completes
/// the live world, sprite staging, HUD layout, occupancy, and camera setup.
pub fn build_level(g: &mut Game, n2: i32, n3: i32) {
    g.level_load_task.progress_percent = 25; // b.f96a = 25
                                             // if (a) { c.S = new int[F*2 * r*2 * 3]; each (i += 3): S[i] = (S[i] & -65536) | 65535 }
    if g.world.rebuild_tiles {
        let len = g
            .world
            .dim1
            .wrapping_mul(2)
            .wrapping_mul(g.world.dim0.wrapping_mul(2))
            .wrapping_mul(3);
        let len = len.max(0) as usize;
        let mut s = vec![0i32; len];
        let mut i4 = 0usize;
        while i4 < len {
            s[i4] = (s[i4] & MASK_HI) | 65535;
            i4 += 3;
        }
        g.canvas.tile_render = s;
    }
    build_vertical_runs(g); // c.V()
    alloc_camera_tile_buffer(g); // c.K()
    build_table_j(g); // c.n()
    build_table_o(g); // c.T()
    build_table_v(g); // c.j()
    alloc_entity_spatial_grid(g); // f();  — a.f()
    build_entity_table(g); // o();  — a.o()
    finish_build_level(g, n2, n3); // b.f96a = 50 … region track
}

/// `c.V:()V` — the tile vertical-run / occlusion builder. Three passes over the
/// level tile grid `a.b` ([`tile_map`](World::tile_map)): pass 1 clears each cell's
/// top marker bit and its 12–14 run bits; pass 2 walks each column upward (window
/// 7) accumulating the length of the unobstructed run of matching floor tiles into
/// bits 12–14 (the near cell) and bits 28–30 (the far cell, top-bit-tagged); pass 3
/// caps every still-untagged cell at the max run (`0x70000000`) and clears the top
/// marker bit. Pure `a.b` bit-manipulation — R8 shape all `iand/ior/ishl/ishr/isub`;
/// `Integer.MIN/MAX_VALUE` = `i32::MIN/MAX`, the `(i8 & 7) << {12,28}` runs never
/// touch bit 31. An empty `a.b` deref-panics exactly as the Java NPE (never on a
/// real map, whose grid is non-empty). The loops mirror the Java column/row index
/// structure (outer over columns) — a faithful transliteration, not iteration.
#[allow(clippy::needless_range_loop)]
fn build_vertical_runs(g: &mut Game) {
    let cols = g.world.tile_map[0].len();
    let rows = g.world.tile_map.len();
    let b = &mut g.world.tile_map;
    // Pass 1: clear the top marker bit and the 12-14 run bits (the Java `| 0` is an
    // identity no-op, dropped).
    for i2 in 0..cols {
        for i3 in 0..rows {
            b[i3][i2] &= i32::MAX;
            b[i3][i2] &= -28673;
        }
    }
    // Pass 2: accumulate the upward vertical run per cell.
    for i5 in 0..cols {
        for i6 in 0..rows {
            let mut i7: i32 = -1;
            let mut i8: i32 = 0;
            while i8 < 7 && i6 as i32 - i8 >= 0 {
                let up = (i6 as i32 - i8) as usize;
                if b[up][i5] & i32::MIN == 0 && (b[up][i5] >> 28) & 7 == i8 {
                    if i7 == -1 {
                        b[i6][i5] = (b[i6][i5] & -28673) | ((i8 & 7) << 12);
                    } else {
                        let far = (i6 as i32 - i7) as usize;
                        b[far][i5] = (b[far][i5] & -1879048193) | ((i8 & 7) << 28);
                        b[far][i5] |= i32::MIN;
                    }
                    i7 = i8;
                }
                i8 += 1;
            }
            if i7 == -1 {
                b[i6][i5] = (b[i6][i5] & -28673) | 28672;
            } else {
                let far = (i6 as i32 - i7) as usize;
                b[far][i5] = (b[far][i5] & -1879048193) | 1879048192;
            }
        }
    }
    // Pass 3: cap untagged cells; clear the top marker bit.
    for i10 in 0..cols {
        for i11 in 0..rows {
            if b[i11][i10] & i32::MIN == 0 {
                b[i11][i10] = (b[i11][i10] & -1879048193) | 1879048192;
            }
            b[i11][i10] &= i32::MAX;
        }
    }
}

/// `c.K:()V` — (re)allocate the camera tile-cache Image buffer and its tile dims.
/// Realized in increment 19 (was collapsed under D28): the cache extents `X`/`s`
/// = `screen/tile + 2` (`java_div`, R8), a mutable `gothic-me` Image sized
/// `X*tile_w × s*tile_h`, and the scroll scratch reset (`H`/`af` = -1, the
/// full-redraw flag `f135a` = true). Java also caches `f132a.getGraphics()` in
/// `f133a`; the port draws through a transient Graphics per refresh instead
/// (same observable), so no Graphics handle is stored. `System.gc()` is a no-op
/// (D7). Numeric shape `[idiv, iadd, imul]`.
pub fn alloc_camera_tile_buffer(g: &mut Game) {
    // X = aC / a.i + 2;  s = l / a.p + 2;
    let cols = java_div(g.canvas.screen_width, g.world.tile_w)
        .unwrap()
        .wrapping_add(2);
    let rows = java_div(g.canvas.screen_height, g.world.tile_h)
        .unwrap()
        .wrapping_add(2);
    g.canvas.cache_cols = cols;
    g.canvas.cache_rows = rows;
    // f132a = Image.createImage(X * a.i, s * a.p);  f133a = f132a.getGraphics();
    let w = cols.wrapping_mul(g.world.tile_w);
    let h = rows.wrapping_mul(g.world.tile_h);
    g.canvas.tile_buffer = Some(gothic_me::Image::create_mutable(w, h));
    g.canvas.tile_buffer_gfx = None;
    // H = -1;  af = -1;  f135a = true;
    g.canvas.cache_col_origin = -1;
    g.canvas.cache_row_origin = -1;
    g.canvas.cache_dirty_full = true;
}

/// `c.n:()V` — allocate the `table_j` build table (`c.j: new int[1 + npc.len][15]`),
/// every cell -1 except col 3 = `0x10000` (the flag that makes `build_entity_table`
/// skip these rows from the spatial-grid registration). shape `[iadd,iinc,iinc]`.
fn build_table_j(g: &mut Game) {
    let n = 1 + g.canvas.npc_entities.len(); // 1 + q.length
    let mut t = vec![vec![-1i32; 15]; n];
    for row in t.iter_mut() {
        // cols 0/4/5 already -1 by the fill; col 3 carries the skip flag.
        row[3] = 65536;
    }
    g.canvas.table_j = t;
}

/// `c.T:()V` — allocate the effect arena: the `table_o` rows (`c.o: new
/// int[8][13]`, every cell -1 with col 3 = 0), the companion particle table
/// (`effect_particles`, `c.b: new short[8][60]`), and the round-robin cursor
/// reset (`effect_cursor = 0`) — the batch-7 arena port retires the D28 note.
pub(crate) fn build_table_o(g: &mut Game) {
    let mut t = vec![vec![-1i32; 13]; 8];
    for row in t.iter_mut() {
        row[3] = 0;
    }
    g.canvas.table_o = t;
    g.canvas.effect_particles = vec![vec![0i16; 60]; 8]; // f127b = new short[8][60]
    g.canvas.effect_cursor = 0; // f250w = 0
}

/// `c.j:()V` — (re)initialize the `table_v` build table. Allocates `c.f244v`
/// (`new int[10][11]`, all 0) and companion target table `f245m` on the first
/// build only, then on every build re-seeds cols 6/0/4/5
/// = -1 and col 3 = 0 (the other cols stay 0). shape `[iinc]`.
fn build_table_v(g: &mut Game) {
    if g.canvas.table_v.is_empty() {
        g.canvas.table_v = vec![vec![0i32; 11]; 10]; // f244v = new int[10][11]
        g.canvas.spell_targets = vec![None; 10]; // f245m = new int[10][] (batch 7)
    }
    for row in g.canvas.table_v.iter_mut() {
        row[6] = -1;
        row[0] = -1;
        row[4] = -1;
        row[5] = -1;
        row[3] = 0;
    }
}

/// `a.c:(II)V` tail (after `a.o()`) — `finish_build_level`. Steps the loading-bar
/// percent to 100 through the ~13 deep builders, sets the region-music/camera zone
/// from the level origin, and clears the pending-teleport + paused flags. With this
/// the whole `build_level` returns, so a live `b.run` runs on into the music tail and
/// `set_state(6)` — the load task **completes** instead of stopping at a boundary.
///
/// Every builder in the tail is represented: player/NPC initialization, sprite
/// staging, HUD layouts, camera centering, stock generation, and the final full-map
/// [`rebuild_occupancy_region`] pass. Remaining JVM/MIDP differences inside callees
/// are explicit host or representation decisions in the audit, not skipped calls.
fn finish_build_level(g: &mut Game, n2: i32, n3: i32) {
    g.level_load_task.progress_percent = 50; // b.f96a = 50 (twice)
    teleport_player(g, n2, n3); // c.m71f(i2, i3)
    build_npc_states(g); // c.m75e()
    build_region_track(g); // a.l()
    build_render_progress(g); // c.a(true, 50, 75)
    g.level_load_task.progress_percent = 75; // 75 (twice)
    g.level_load_task.progress_percent = 77;
    build_particles(g); // c.m()
    g.level_load_task.progress_percent = 79;
    init_quickslot_layout(g); // c.R() (batch 6, nee build_projectiles)
    g.level_load_task.progress_percent = 81;
    build_spells(g); // c.v()
    g.level_load_task.progress_percent = 84;
    init_target_plate_layout(g); // c.q() (batch 6, nee build_scripts)
    g.level_load_task.progress_percent = 86;
    // c.r() — `compute_conversation_region`: ported in canvas.rs but previously an
    // ORPHAN (no caller) while this step was a "build_hud" no-op collapse — every
    // live conversation ran with a 0x0 region (crosswalk finding G-7). Wired.
    crate::canvas::compute_conversation_region(g); // c.r()
    g.level_load_task.progress_percent = 88;
    center_camera(g); // c.ad()
    g.level_load_task.progress_percent = 90;
    build_door_stock(g); // a.b() = m47b — the chest-door container sweep
    g.level_load_task.progress_percent = 93;
    build_container_stock(g); // a.p() — the merchant/chest stock rolls
    g.level_load_task.progress_percent = 95;
    // c.a(0, 0, b[0].length * 2, b.length * 2, true) — the terrain/occupancy staging
    // over the WHOLE cell grid (the array dims, not a.r/a.F, faithfully).
    let cols2 = (g.world.tile_map[0].len() as i32).wrapping_mul(2);
    let rows2 = (g.world.tile_map.len() as i32).wrapping_mul(2);
    rebuild_occupancy_region(g, 0, 0, cols2, rows2, true);
    g.level_load_task.progress_percent = 97;
    g.level_load_task.progress_percent = 100; // b.f96a = 100
                                              // switch ((short)((N & -65536) >> 16)) — the level-origin high word selects the
                                              // region music / camera zone (c.ad field).
    let zone = ((g.world.level_origin & MASK_HI) >> 16) as i16 as i32;
    g.canvas.region_music_track = match zone {
        3 | 5 => 4,
        4 | 6 => 5,
        7 => 6,
        _ => 3,
    };
    g.canvas.hud_action_id = -1; // Q = -1 (jadx f253Q — the ONE c.Q:I, G-6)
    g.canvas.paused = false; // c.y = false
                             // System.gc() — a no-op (D7).
}

// The `finish_build_level` builders retain their recovered method identities so the
// Java call sequence stays directly traceable.

/// `c.m71f:(II)V` — `teleport_player`. Position the player at the map spawn tile
/// `(n2, n3)` and (re)link it into the entity grid there. It sets the pixel
/// position `w[4]/w[5] = (tile << 12) + 2048`, the combat/target resets (`ae`/`C` = -1,
/// `attack_cooldown` = -1, `auto_target_suppressed` = true), and the `place_entity`
/// (`a.a(w, n2, n3)`) that moves the player from its `build_entity_table` link to the
/// spawn tile. The door-facing override and complete composed-character model
/// reset (frame, state, all channels, and walk animation) are included. Numeric
/// shape `[ishl, iadd, ishl, iadd]`.
fn teleport_player(g: &mut Game, n2: i32, n3: i32) {
    g.canvas.player_state[4] = (n2.wrapping_shl(12)).wrapping_add(2048); // w[4] = (i2 << 12) + 2048
    g.canvas.player_state[5] = (n3.wrapping_shl(12)).wrapping_add(2048); // w[5] = (i3 << 12) + 2048
    if g.world.door_facing >= 0 {
        // The door-facing override set by the trigger-script facing opcode 46 before a
        // map-teleport: face the player that way on arrival, then reset the sentinel
        // (increment 33, retires the D28 `a.e` collapse — one owner with opcode 46).
        g.canvas.player_state[30] = g.world.door_facing; // w[30] = a.e
        g.world.door_facing = -1; // a.e = -1
    }
    g.canvas.combat_target = -1; // ae = -1
    g.canvas.melee_lock_target = -1; // C = -1
    g.canvas.attack_cooldown = -1; // f161d = -1
    g.canvas.auto_target_suppressed = true; // f160m = true
                                            // c.d(w,0) + c.e(w,0): BIND the player to model slot 0 (the hero, 100.mdl) and set
                                            // its initial entity/anim state, so the composed-character render (`render_model`)
                                            // has a loaded model and valid pose.
    let player = EntityRef {
        src: EntitySource::Player,
        row: 0,
    };
    crate::model::set_model(g, player, 0); // c.d(w, 0)
    crate::model::set_ie(&mut g.canvas.player_state, 0); // c.e(w, 0)
    crate::model::reset_model_pose(g, player); // c.i + channel loops + c.f(w, 0)
    place_entity(g, player, n2, n3); // a.a(w, i2, i3)
}
/// `c.m75e:()V` — **NPC/AI init** ([`crate::npc::init_entities_after_load`]). The init
/// columns (`col20/col22 = -1`, timers, base attack range, combat tile), killed-spawn
/// mask, `active_enemy_count`, and the complete per-creature model/equipment/animation
/// tail are ported. Its `active_enemy_count` correctly steers the b.run music branch.
fn build_npc_states(g: &mut Game) {
    crate::npc::init_entities_after_load(g);
}
/// Test-only accessor: prove `finish_build_level`'s NPC-init step (`c.m75e`) is wired to
/// the ported `init_entities_after_load`.
#[cfg(test)]
pub(crate) fn build_npc_states_for_test(g: &mut Game) {
    build_npc_states(g);
}
/// `a.l:()V` — `request_level_sprites` (batch 9; nee the "region track"
/// collapse-era guess): mark every sprite page this level needs into the sprite
/// request set (`mark_sprite_request`, `c.g:(II)V`): the level-origin tile pages
/// (both halves of `a.N`), each exit's `def_w` door sprite and its highlight twin
/// (`(id - 8) + 185`), then every row of the six def tables — retail stages them
/// through the `a.c:[[[I` alias array (`c[0..5] = c.f113e/f114p/h/r/u/f117c`);
/// under R4 the six tables are iterated directly (the aliases carry no state).
/// R8: the col-1 lo/hi split is the `(short)` pair.
fn build_region_track(g: &mut Game) {
    let n = g.world.level_origin;
    crate::sprite::mark_sprite_request(g, (n & 0xFFFF) as i16 as i32, 0);
    crate::sprite::mark_sprite_request(g, ((n & MASK_HI) >> 16) as i16 as i32, 0);
    for i2 in 0..g.canvas.placement_exits.len() {
        let id = g.canvas.placement_exits[i2][4] as usize;
        let sprite = g.canvas.def_w[id][1];
        crate::sprite::mark_sprite_request(g, sprite, 0);
        crate::sprite::mark_sprite_request(g, (sprite - 8) + 185, 0);
    }
    for t in 0..6usize {
        let rows = match t {
            0 => g.canvas.def_e.len(),
            1 => g.canvas.def_p.len(),
            2 => g.canvas.def_h.len(),
            3 => g.canvas.def_r.len(),
            4 => g.canvas.def_u.len(),
            _ => g.canvas.def_c.len(),
        };
        for i4 in 0..rows {
            let v = match t {
                0 => g.canvas.def_e[i4][1],
                1 => g.canvas.def_p[i4][1],
                2 => g.canvas.def_h[i4][1],
                3 => g.canvas.def_r[i4][1],
                4 => g.canvas.def_u[i4][1],
                _ => g.canvas.def_c[i4][1],
            };
            crate::sprite::mark_sprite_request(
                g,
                (v & 0xFFFF) as i16 as i32,
                ((v & MASK_HI) >> 16) as i16 as i32,
            );
        }
    }
}
/// `c.a:(ZII)V` — `load_flagged_sprites`: the staged sprite load, now the real
/// ported pass (the collapse is retired — the marked pages load during the
/// build exactly as retail, restoring the invariant the tile painter's G-13
/// crash surface depends on).
fn build_render_progress(g: &mut Game) {
    crate::sprite::load_flagged_sprites(g, true, 50, 75); // c.a(true, 50, 75)
}
/// `c.m:()V` — `build_info_plate_layout` (batch 9; nee the "particle-FX"
/// collapse-era guess): the overworld location-banner plate — resolve the banner
/// text (`localized_text(315)` into `location_banner`), read the plate sprite
/// metrics (sprites 155/152 loaded default), pick the wide or narrow layout by
/// the banner width vs the screen, set `hud_top_margin` (`f252u`), and arm the
/// region-11 scroll bounds + font slot 11. R8: the `(byte)` glyph height, the
/// shifts, and the width compare are verbatim.
fn build_particles(g: &mut Game) {
    let mut s2 = 0i32;
    let mut s3 = 0i32;
    let mut s4 = 0i32;
    let banner = crate::shell_localization::localized_text(g, 315); // f251d = HG.m9a(315)
    g.canvas.location_banner = Some(banner.clone());
    if crate::sprite::load_sprite_frame_default(g, 155)
        && crate::sprite::load_sprite_frame_default(g, 152)
    {
        s2 = g.canvas.sprite_meta[1705] as i32;
        s3 = g.canvas.sprite_meta[1672] as i32;
        s4 = g.canvas.sprite_meta[1673] as i32;
    }
    let s5 = if s2 > s3 { s2 } else { s3 };
    let mut s6 = ((gothic_jvm::ishr(g.canvas.font_metrics[2], 16) & 255) as i8) as i32;
    let font2 = g.canvas.fonts[2].expect("fonts[2] populated (HG.m2a / injected)");
    let (i2, i3);
    if font2.string_width(&banner) >= g.canvas.screen_width - ((4 + s5) << 1) {
        i2 = 4;
        i3 = 4 + s4;
        g.canvas.hud_top_margin = s6 + (s4 << 1) + 8; // f252u = s6 + (s4 << 1) + 8
    } else {
        i2 = 4 + s5;
        i3 = 4;
        if s6 < s4 {
            s6 = s4;
        }
        g.canvas.hud_top_margin = s6 + 8;
    }
    let w = g.canvas.screen_width - (i2 << 1);
    crate::canvas::set_scroll_region_bounds(g, 11, i2, i3, w, s6, 156);
    crate::canvas::set_font_slot(g, 11, -2, 0);
}
/// `c.R:()V` — `init_quickslot_layout` (batch 6; nee the placeholder
/// build_projectiles): alloc the 16-short cell position table and compute the
/// quickslot layout.
fn init_quickslot_layout(g: &mut Game) {
    g.canvas.quickslot_slot_pos = vec![0i16; 16];
    build_quickslot_layout(g);
}

/// `c.d:()V` (jadx `m59d`) — `build_quickslot_layout` (batch 6): the 2x4
/// quickslot grid — the horizontal/vertical gaps (min 4), the centred
/// bottom-anchored origin with the per-row x reset (the bytecode's saved
/// local; jadx mangles it to `i3 = i3`), the caption box under the grid, and
/// the scroll-region-5 + font-slot-5 arm for the caption draw.
pub(crate) fn build_quickslot_layout(g: &mut Game) {
    let mut cell = 0usize;
    let w126 = g.canvas.sprite_regions[126]
        .as_ref()
        .expect("sprite 126 loaded")[3] as i32;
    let w150 = g.canvas.sprite_regions[150]
        .as_ref()
        .expect("sprite 150 loaded")[3] as i32;
    let h150 = g.canvas.sprite_regions[150]
        .as_ref()
        .expect("sprite 150 loaded")[4] as i32;
    let mut gap_x = g.canvas.screen_width - (w126 << 1) - w150 * 4;
    gap_x = gothic_jvm::java_div(gap_x, 5).unwrap();
    if gap_x < 4 {
        gap_x = 4;
    }
    g.canvas.quickslot_gap_x = gap_x;
    let mut gap_y = ((g.canvas.sprite_meta[1530] as i32 + g.canvas.sprite_meta[1607] as i32)
        - (h150 << 1))
        >> 1;
    if gap_y < 4 {
        gap_y = 4;
    }
    g.canvas.quickslot_gap_y = gap_y;
    let mut x = (g.canvas.screen_width - w150 * 4 - gap_x * 3) >> 1;
    let mut y = g.canvas.screen_height - g.canvas.sprite_meta[1530] as i32;
    let y_cap = g.canvas.screen_height - (h150 + gap_y) * 2;
    if y > y_cap {
        y = y_cap;
    }
    let top = y;
    let x0 = x;
    for _row in 0..2 {
        for _col in 0..4 {
            g.canvas.quickslot_slot_pos[cell << 1] = x as i16;
            g.canvas.quickslot_slot_pos[(cell << 1) + 1] = y as i16;
            cell += 1;
            x += w150 + gap_x;
        }
        x = x0;
        y += h150 + gap_y;
    }
    g.canvas.quickslot_caption_w = ((w150 + gap_x) * 4 - gap_x) as i16;
    g.canvas.quickslot_caption_h =
        ((((g.canvas.font_metrics[1] >> 16) & 0xFF) as i8 as i32) + 4) as i16;
    g.canvas.quickslot_caption_x = x as i16;
    g.canvas.quickslot_caption_y = (top - g.canvas.quickslot_caption_h as i32 - gap_y) as i16;
    let (cx, cy, cw, ch) = (
        g.canvas.quickslot_caption_x as i32,
        g.canvas.quickslot_caption_y as i32,
        g.canvas.quickslot_caption_w as i32,
        g.canvas.quickslot_caption_h as i32,
    );
    crate::canvas::set_scroll_region_bounds(g, 5, cx, cy, cw, ch, 156);
    crate::canvas::set_font_slot(g, 5, -2, 0);
}
/// `c.v:()V` — `build_prompt_layout` (batch 9; nee the "active-spell"
/// collapse-era guess): reset the interaction probe (`interaction_target_id` /
/// `pick_object_kind` = -1, `tooltip_text` = "") and arm the region-6
/// interaction-prompt scroll bounds from the frame sprite metrics + the font-1
/// glyph height, clamped above the bottom chrome. R8: the metric sums and the
/// `l - (...)` clamps are verbatim.
fn build_spells(g: &mut Game) {
    g.canvas.interaction_target_id = -1; // ai = -1
    g.canvas.pick_object_kind = -1; // f148b = -1
    g.canvas.tooltip_text = Some(String::new()); // f150i = ""
    let i2 = g.canvas.sprite_meta[1518] as i32 + g.canvas.sprite_meta[1386] as i32 + 5;
    let i3 = ((gothic_jvm::ishr(g.canvas.font_metrics[1], 16) & 255) as i8) as i32 + 4 + 5;
    let mut i4 = g.canvas.screen_height
        - ((g.canvas.sprite_meta[1387] as i32 + g.canvas.sprite_meta[1607] as i32) - 7);
    let i5 = (g.canvas.screen_width - 2 * i2) - 1;
    let i6 = g.canvas.screen_height - (i3 + 5);
    if i4 > i6 {
        i4 = i6;
    }
    crate::canvas::set_scroll_region_bounds(g, 6, i2 + 4, i4 + 4, i5 - 8, i3, 532);
}
/// `c.q:()V` — `init_target_plate_layout` (batch 6; nee the placeholder
/// build_scripts): run the target-plate layout.
fn init_target_plate_layout(g: &mut Game) {
    build_target_plate_layout(g);
}

/// `c.b:()V` (jadx `m62b`) — `build_target_plate_layout` (batch 6): the
/// top-of-screen target plate — x = width/8, width = the rest, height = the
/// slot-2 font byte + 4; scroll region 4 + font slot 4 arm the label draw.
pub(crate) fn build_target_plate_layout(g: &mut Game) {
    let x = ishr(g.canvas.screen_width, 3);
    let w = g.canvas.screen_width - (x << 1);
    let h = (((g.canvas.font_metrics[2] >> 16) & 0xFF) as i8 as i32) + 4;
    crate::canvas::set_scroll_region_bounds(g, 4, x + 4, 4, w - 8, h, 156);
    crate::canvas::set_font_slot(g, 4, -2, 0);
    g.canvas.target_plate_x = x;
    g.canvas.target_plate_w = g.canvas.screen_width - (x << 1);
    g.canvas.target_plate_h = h;
}

/// `c.d:(I)V` (jadx `m63d`) — `set_target_plate` (batch 6): refresh the TARGET
/// plate from NPC row `npc` — -1 clears the label; else the label is the def's
/// display name and the fill is the HP fraction of the plate width (col-12
/// low/high; a 0 max fills whole, out-of-range clamps to 0).
pub(crate) fn set_target_plate(g: &mut Game, npc: i32) {
    if npc == -1 {
        g.canvas.target_plate_text = None;
        return;
    }
    let def = g.canvas.npc_entities[npc as usize][11];
    let name_id = g.canvas.npc_defs[def as usize][0];
    g.canvas.target_plate_text = Some(crate::shell_localization::localized_text(g, name_id));
    let hp = (g.canvas.npc_entities[npc as usize][12] & 0xFFFF) as i16 as i32;
    let max_hp =
        ((g.canvas.npc_entities[npc as usize][12] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
    if max_hp != 0 {
        g.canvas.target_plate_fill =
            gothic_jvm::java_div(g.canvas.target_plate_w.wrapping_mul(hp), max_hp).unwrap();
    } else {
        g.canvas.target_plate_fill = g.canvas.target_plate_w;
    }
    if g.canvas.target_plate_fill < 0 {
        g.canvas.target_plate_fill = 0;
    }
    if g.canvas.target_plate_fill > g.canvas.target_plate_w {
        g.canvas.target_plate_fill = 0;
    }
}
/// `c.ad:()V` — `snap_camera_to_player`: centre the camera on the player's
/// fixed-point anchor (`f166q/f167c = (w[4|5] * a.i >> 12) - (screen >> 1)`) and
/// run one [`crate::canvas::update_camera`] step (`c.k`). The batch-9 port
/// retires the render-camera collapse — the camera fields are live now.
fn center_camera(g: &mut Game) {
    g.canvas.camera_x = ((g.canvas.player_state[4].wrapping_mul(g.world.tile_w)) >> 12)
        .wrapping_sub(g.canvas.screen_width >> 1);
    g.canvas.camera_y = ((g.canvas.player_state[5].wrapping_mul(g.world.tile_w)) >> 12)
        .wrapping_sub(g.canvas.screen_height >> 1);
    crate::canvas::update_camera(g); // c.k()
}
/// `a.a:()I` (jadx `m46a`) — `first_occupied_q_slot`: the first of the
/// interaction target's four `c.Q` container slots holding a positive count
/// (via [`crate::canvas::resolve_container_slot_base`]), else -1. The shop open
/// seeds `container_tab` with it.
pub(crate) fn first_occupied_q_slot(g: &Game) -> i32 {
    let base = crate::canvas::resolve_container_slot_base(g, g.canvas.interaction_target_id, None);
    for i2 in 0..4i32 {
        let v = g.canvas.container_contents[(base.wrapping_add(i2)) as usize];
        if ((v & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32 > 0 {
            return i2;
        }
    }
    -1
}

/// `a.g:()V` — `cycle_menu_slot_forward`: step the container tab (`HG.G`)
/// forward modulo 4; if the landed slot's count is empty, recurse to the next
/// stocked tab (via [`first_occupied_q_slot`]) or reset to 0 when the holder
/// has nothing. The menu-21 RIGHT tab handler.
pub(crate) fn cycle_menu_slot_forward(g: &mut Game) {
    let base = crate::canvas::resolve_container_slot_base(g, g.canvas.interaction_target_id, None);
    g.shell.container_tab += 1;
    if g.shell.container_tab >= 4 {
        g.shell.container_tab = 0;
    }
    let v = g.canvas.container_contents[(base + g.shell.container_tab) as usize];
    if ((v & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32 <= 0 {
        if first_occupied_q_slot(g) >= 0 {
            cycle_menu_slot_forward(g);
        } else {
            g.shell.container_tab = 0;
        }
    }
}

/// `a.d:()V` — `cycle_menu_slot_back`: the LEFT twin of
/// [`cycle_menu_slot_forward`] — step back modulo 4 with the same
/// empty-slot recursion (note the retail empty-holder reset goes to 0, not 3).
pub(crate) fn cycle_menu_slot_back(g: &mut Game) {
    let base = crate::canvas::resolve_container_slot_base(g, g.canvas.interaction_target_id, None);
    g.shell.container_tab -= 1;
    if g.shell.container_tab < 0 {
        g.shell.container_tab = 3;
    }
    let v = g.canvas.container_contents[(base + g.shell.container_tab) as usize];
    if ((v & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32 <= 0 {
        if first_occupied_q_slot(g) >= 0 {
            cycle_menu_slot_back(g);
        } else {
            g.shell.container_tab = 0;
        }
    }
}

/// Seed one `c.Q` container slot to `0x0000FFFF` (head -1, count 0) — the retail
/// four-store pattern nets to this single value.
fn q_seed(g: &mut Game, slot: usize) {
    g.canvas.container_contents[slot] &= MASK_HI;
    g.canvas.container_contents[slot] |= 0xFFFF;
    g.canvas.container_contents[slot] &= 0xFFFF;
    g.canvas.container_contents[slot] |= 0;
}

/// One `build_container_stock` roll section: fill container slot `slot` with
/// `HG.b(5, 15)` picks from the category table `cat` (0 -> `c.i`+`def_e`,
/// 1 -> `c.n`+`def_p`, 2 -> `c.f121y`+`def_h`): the def pick is uniform below the
/// first affix-flagged def (col3 & 1) minus one; `def25` gates the generate roll
/// (`HG.e(100) < def[25]`); each materialized row is def-applied
/// ([`apply_placement_category_def`]), hidden (0x10000), unlinked when placed
/// (col3 & 2), duplicate-merged against the chain (same col4 and both sides'
/// cols 6/7 clear -> col4 = -1), else PREPENDED (col1 low = the old head; the
/// slot head low = this entity index). The slot's high half takes the expected
/// count roll up front.
fn stock_roll(g: &mut Game, slot: usize, def25: i32, cat: u8) {
    // n5 = the pick bound: the first (col3 & 1) def row minus 1, else the length.
    let bound = {
        let table = match cat {
            0 => &g.canvas.def_e,
            1 => &g.canvas.def_p,
            _ => &g.canvas.def_h,
        };
        let mut n5 = table.len() as i32;
        for (i, r) in table.iter().enumerate() {
            if (r[3] & 1) != 0 {
                n5 = i as i32 - 1;
                break;
            }
        }
        n5
    };
    let ib = random_in_range(g, 5, 15);
    g.canvas.container_contents[slot] &= 0xFFFF;
    g.canvas.container_contents[slot] |= (ib as i16 as i32).wrapping_shl(16) & MASK_HI;
    for _ in 0..ib {
        let ia = crate::canvas::free_instance_row(match cat {
            0 => &g.canvas.placement_category_0,
            1 => &g.canvas.placement_category_1,
            _ => &g.canvas.placement_category_2,
        });
        if ia < 0 {
            continue;
        }
        let pick = crate::shell_random::random_below(g, bound);
        let flagged = crate::shell_random::random_below(g, 100) < def25;
        let s3 = {
            let table = match cat {
                0 => &g.canvas.placement_category_0,
                1 => &g.canvas.placement_category_1,
                _ => &g.canvas.placement_category_2,
            };
            (table[ia as usize][2] & 0xFFFF) as i16 as i32
        };
        let er = g.world.entities[s3 as usize];
        // a(iE, z, d[s3]) — take/apply/replace around the shared-borrow helpers.
        let mut row = std::mem::take(entity_row_mut(g, er));
        apply_placement_category_def(g, pick, flagged, &mut row);
        row[3] |= 65536; // hidden while stocked
        let placed = (row[3] & 2) != 0;
        *entity_row_mut(g, er) = row;
        if placed {
            unlink_entity(g, er); // a.m34b(d[s3])
        }
        // The duplicate-merge scan over the chain.
        let s4 = (g.canvas.container_contents[slot] & 0xFFFF) as i16 as i32;
        let (c4, c6, c7) = {
            let r = entity_row(g, er);
            (r[4], r[6], r[7])
        };
        let mut merged = false;
        let mut s5 = s4;
        while s5 != -1 {
            let n = entity_row(g, g.world.entities[s5 as usize]);
            if n[4] == c4 && n[6] == -1 && n[7] == -1 && c6 == -1 && c7 == -1 {
                merged = true;
                break;
            }
            s5 = (n[1] & 0xFFFF) as i16 as i32;
        }
        if merged {
            entity_row_mut(g, er)[4] = -1;
            continue;
        }
        // The prepend: col1 low = the old head; the slot head low = this index.
        {
            let r = entity_row_mut(g, er);
            r[1] &= MASK_HI;
            r[1] |= s4 & 0xFFFF;
        }
        g.canvas.container_contents[slot] &= MASK_HI;
        g.canvas.container_contents[slot] |= (s3 as i16 as i32) & 0xFFFF;
    }
}

/// `a.b:()V` (jadx `m47b`) — `build_door_stock` (batch 5; retires the container
/// compensations with [`build_container_stock`]): for every chest/container door
/// (an exit row whose col-8 low byte is 4 or 8) assign the next `c.Q` slot into
/// its col-9 low, seed the head -1, then sweep the door tile's spatial-grid chain
/// collecting every item-ish entity (col-3 flags 0x100/0x200/0x40/0x80/0x400/
/// 0x2000) into the container: hide (0x10000), unlink when placed, prepend, and
/// finally stamp the collected count into the slot's high half.
pub fn build_door_stock(g: &mut Game) {
    if g.canvas.container_contents.is_empty() {
        g.canvas.container_contents = vec![0i32; g.world.tally_c.max(0) as usize];
        g.world.tally_c = 0;
    }
    for i2 in 0..g.canvas.placement_exits.len() {
        let b2 = (g.canvas.placement_exits[i2][8] & 0xFF) as i8 as i32;
        if b2 != 4 && b2 != 8 {
            continue;
        }
        g.canvas.placement_exits[i2][9] &= MASK_HI;
        g.canvas.placement_exits[i2][9] |= (g.world.tally_c as i16 as i32) & 0xFFFF;
        let s2 = (g.canvas.placement_exits[i2][9] & 0xFFFF) as i16 as i32 as usize;
        g.canvas.container_contents[s2] &= MASK_HI;
        g.canvas.container_contents[s2] |= 0xFFFF;
        g.world.tally_c = g.world.tally_c.wrapping_add(1);
        let tx = (g.canvas.placement_exits[i2][0] & 0xFFFF) as i16 as i32;
        let ty = ((g.canvas.placement_exits[i2][0] & MASK_HI) >> 16) as i16 as i32;
        let mut i3 = g.world.entity_spatial_grid[ty as usize][tx as usize];
        let mut i4 = 0i32;
        while i3 != -1 {
            let next = {
                let r = entity_row(g, g.world.entities[i3 as usize]);
                (r[1] & 0xFFFF) as i16 as i32
            };
            let flags = entity_row(g, g.world.entities[i3 as usize])[3];
            if (flags & 0x100) != 0
                || (flags & 0x200) != 0
                || (flags & 0x40) != 0
                || (flags & 0x80) != 0
                || (flags & 0x400) != 0
                || (flags & 0x2000) != 0
            {
                let er = g.world.entities[i3 as usize];
                entity_row_mut(g, er)[3] |= 65536;
                if entity_row(g, er)[3] & 2 != 0 {
                    unlink_entity(g, er);
                }
                let s4 = (g.canvas.placement_exits[i2][9] & 0xFFFF) as i16 as i32 as usize;
                let s5 = (g.canvas.container_contents[s4] & 0xFFFF) as i16 as i32;
                {
                    let r = entity_row_mut(g, er);
                    r[1] &= MASK_HI;
                    r[1] |= s5 & 0xFFFF;
                }
                g.canvas.container_contents[s4] &= MASK_HI;
                g.canvas.container_contents[s4] |= (i3 as i16 as i32) & 0xFFFF;
                i4 += 1;
            }
            i3 = next;
        }
        g.canvas.container_contents[s2] &= 0xFFFF;
        g.canvas.container_contents[s2] |= (i4 as i16 as i32).wrapping_shl(16) & MASK_HI;
    }
}

/// `a.p:()V` — `build_container_stock` (batch 5; the a.p stock builder): allocate
/// the ONE `c.Q` container-contents table (sized by the placement tally `c`,
/// which then restarts as the slot cursor) once, then give every merchant/chest
/// creature (def type 7/8) its FOUR consecutive slots — col-17 low takes the
/// first: a type-7 rolls category-0 (def_e picks) and category-1 (def_p) stock,
/// EVERY 7/8 rolls the def_r gold/consumable stock into fresh
/// `placement_objects` rows (rows gated on `def_r[i][5] != 0` and the player's
/// col-18 progress; type 7 counts 100..300 else 5..10), and a type-8 rolls
/// category-2 (def_h) stock.
pub fn build_container_stock(g: &mut Game) {
    if g.canvas.container_contents.is_empty() {
        g.canvas.container_contents = vec![0i32; g.world.tally_c.max(0) as usize];
        g.world.tally_c = 0;
    }
    for i2 in 0..g.canvas.npc_entities.len() {
        let (d27, def25) = {
            let d = g.canvas.npc_entities[i2][11] as usize;
            (g.canvas.npc_defs[d][27], g.canvas.npc_defs[d][25])
        };
        if d27 != 7 && d27 != 8 {
            continue;
        }
        g.canvas.npc_entities[i2][17] &= MASK_HI;
        g.canvas.npc_entities[i2][17] |= (g.world.tally_c as i16 as i32) & 0xFFFF;
        let s2 = (g.canvas.npc_entities[i2][17] & 0xFFFF) as i16 as i32 as usize;
        q_seed(g, s2);
        g.world.tally_c = g.world.tally_c.wrapping_add(1);
        if d27 == 7 {
            stock_roll(g, s2, def25, 0);
        }
        let i6 = s2 + 1;
        q_seed(g, i6);
        g.world.tally_c = g.world.tally_c.wrapping_add(1);
        if d27 == 7 {
            stock_roll(g, i6, def25, 1);
        }
        let i10 = i6 + 1;
        q_seed(g, i10);
        g.world.tally_c = g.world.tally_c.wrapping_add(1);
        // The def_r stock section (every type 7/8).
        let mut i11 = 3i32;
        let mut len3 = g.canvas.def_r.len() as i32 - 1;
        if d27 == 7 {
            i11 = 1;
            len3 = 2;
        }
        let ib3 = random_in_range(g, 5, 15);
        g.canvas.container_contents[i10] &= 0xFFFF;
        g.canvas.container_contents[i10] |= (ib3 as i16 as i32).wrapping_shl(16) & MASK_HI;
        let mut i12 = i11;
        while i12 <= len3 {
            let gate = g.canvas.def_r[i12 as usize][5];
            if gate != 0 && g.canvas.player_state[18] >= gate {
                let ia = crate::canvas::free_instance_row(&g.canvas.placement_objects);
                if ia >= 0 {
                    let s9 = (g.canvas.placement_objects[ia as usize][2] & 0xFFFF) as i16 as i32;
                    g.canvas.placement_objects[ia as usize][4] = i12;
                    g.canvas.placement_objects[ia as usize][6] = if d27 == 7 {
                        random_in_range(g, 100, 300)
                    } else {
                        random_in_range(g, 5, 10)
                    };
                    let er = g.world.entities[s9 as usize];
                    entity_row_mut(g, er)[3] |= 65536;
                    if entity_row(g, er)[3] & 2 != 0 {
                        unlink_entity(g, er);
                    }
                    let s10 = (g.canvas.container_contents[i10] & 0xFFFF) as i16 as i32;
                    {
                        let r = entity_row_mut(g, er);
                        r[1] &= MASK_HI;
                        r[1] |= s10 & 0xFFFF;
                    }
                    g.canvas.container_contents[i10] &= MASK_HI;
                    g.canvas.container_contents[i10] |= (s9 as i16 as i32) & 0xFFFF;
                }
            }
            i12 += 1;
        }
        let i13 = i10 + 1;
        q_seed(g, i13);
        g.world.tally_c = g.world.tally_c.wrapping_add(1);
        if d27 == 8 {
            stock_roll(g, i13, def25, 2);
        }
    }
}

/// `c.a:(I)V` (jadx `m82a`) — `spawn_death_loot`: turn the dying creature `index` into
/// a lootable corpse (retires the [`handle_entity_death`](crate::npc) `c.Q[-1]` crash;
/// finding G-161). Reserve the next `c.Q` (`container_contents`) slot (seed head -1,
/// count 0; advance the `a.c` (`tally_c`) cursor), stamp the slot into the corpse's own
/// col-17 low half and the item count into the slot's high half — the pointer
/// [`pick_object_at_tile`] later reads to open the corpse.
///
/// **Cols 14/15/16 PORTED (G-162 closure):** the three worn-gear sections between
/// the seed and the tail — the two weapon hands (col 14/15, `placement_category_0`
/// instances gated by the `def_e` affix flag / the instance's own 0x20000 generate
/// flag / a 50% coin flip) and the secondary/armor slot (col 16, `placement_category_1`
/// / `def_p`) — each prepend their materialized `a.d` (`entities`) def onto the slot's
/// chain and bump `count`. They read the equipment-instance rows the D29 equipment roll
/// ([`crate::npc::equipment_roll`], now ported) MATERIALIZES: `npc_entities[index][14/15/16]`
/// is either a live `placement_category_0/1` instance row (col-2 = a valid `entities`
/// index stamped by [`build_entity_table`], col-4 = a valid `def_e`/`def_p` id) or `-1`
/// (voided, skipped by the `>= 0` guard). The `||` short-circuit preserves the RNG draw
/// count exactly (`HG.e(100)` is drawn only when both flags are clear).
///
/// **Cols 17/18/19/28:** the remaining carried-item sections are live too. The two packed
/// col-17/18 references select `placement_objects`, `placement_category_2`, or
/// `placement_items` by kind 2/3/5; col 19 names a `placement_objects` row; and positive
/// col-28 gold materializes a fresh object row whose def tier follows the first bow/arrow
/// weapon class. Each resolved world-entity id is prepended to the same corpse chain.
// The col 14/15/16 `if equipN >= 0 { if (affix gate) {` pairs keep the retail TWO nested
// ifs verbatim (the outer `>= 0` guard and the inner affix/coin gate are distinct branches
// in the bytecode); collapsing them to one `&&` would fuse two crosswalked operations.
#[allow(clippy::collapsible_if)]
pub(crate) fn spawn_death_loot(g: &mut Game, index: usize) {
    // Locals 1 and 2 are set to 0 and never read (faithful to the bytecode's dead stores).
    let _unused1 = 0i32;
    let _unused2 = 0i32;
    let slot = g.world.tally_c;
    let mut count = 0i32;
    g.canvas.container_contents[slot as usize] &= MASK_HI;
    g.canvas.container_contents[slot as usize] |= 0xFFFF;
    g.canvas.container_contents[slot as usize] &= 0xFFFF;
    g.canvas.container_contents[slot as usize] |= 0;
    g.world.tally_c = g.world.tally_c.wrapping_add(1);

    // col 14 — the first weapon hand (category-0 instance, def_e affix gate). The
    // pick links when the def's affix flag (`def_e[cat0[e][4]][3] & 1`), the
    // instance's own generate flag (`cat0[e][3] & 0x20000`), or a 50% coin flip
    // (`HG.e(100) >= 50`) holds; the `||` short-circuit preserves the RNG draw count.
    let equip0 = g.canvas.npc_entities[index][14];
    if equip0 >= 0 {
        if (g.canvas.def_e[g.canvas.placement_category_0[equip0 as usize][4] as usize][3] & 1) != 0
            || (g.canvas.placement_category_0[equip0 as usize][3] & 0x20000) != 0
            || crate::shell_random::random_below(g, 100) >= 50
        {
            let def0 = (g.canvas.placement_category_0[equip0 as usize][2] & 0xFFFF) as i16; // (short) def id in a.d
            let head = (g.canvas.container_contents[slot as usize] & 0xFFFF) as i16; // (short) old list head
            let er = g.world.entities[def0 as usize]; // a.d[def0]
            entity_row_mut(g, er)[1] &= MASK_HI; // a.d[def0][1] &= 0xFFFF0000
            entity_row_mut(g, er)[1] |= (head as i32) & 0xFFFF; // a.d[def0][1] |= (short)head & 0xFFFF (next = old head)
            g.canvas.container_contents[slot as usize] &= MASK_HI; // Q[slot] &= 0xFFFF0000
            g.canvas.container_contents[slot as usize] |= (def0 as i32) & 0xFFFF; // Q[slot] |= (short)def0 & 0xFFFF (head = new)
            count += 1;
        }
    }

    // col 15 — the second weapon hand (category-0 instance, identical to col 14).
    let equip1 = g.canvas.npc_entities[index][15];
    if equip1 >= 0 {
        if (g.canvas.def_e[g.canvas.placement_category_0[equip1 as usize][4] as usize][3] & 1) != 0
            || (g.canvas.placement_category_0[equip1 as usize][3] & 0x20000) != 0
            || crate::shell_random::random_below(g, 100) >= 50
        {
            let def1 = (g.canvas.placement_category_0[equip1 as usize][2] & 0xFFFF) as i16;
            let head = (g.canvas.container_contents[slot as usize] & 0xFFFF) as i16;
            let er = g.world.entities[def1 as usize];
            entity_row_mut(g, er)[1] &= MASK_HI;
            entity_row_mut(g, er)[1] |= (head as i32) & 0xFFFF;
            g.canvas.container_contents[slot as usize] &= MASK_HI;
            g.canvas.container_contents[slot as usize] |= (def1 as i32) & 0xFFFF;
            count += 1;
        }
    }

    // col 16 — the secondary/armor slot (category-1 instance, def_p affix gate).
    let equip2 = g.canvas.npc_entities[index][16];
    if equip2 >= 0 {
        if (g.canvas.def_p[g.canvas.placement_category_1[equip2 as usize][4] as usize][3] & 1) != 0
            || (g.canvas.placement_category_1[equip2 as usize][3] & 0x20000) != 0
            || crate::shell_random::random_below(g, 100) >= 50
        {
            let def2 = (g.canvas.placement_category_1[equip2 as usize][2] & 0xFFFF) as i16;
            let head = (g.canvas.container_contents[slot as usize] & 0xFFFF) as i16;
            let er = g.world.entities[def2 as usize];
            entity_row_mut(g, er)[1] &= MASK_HI;
            entity_row_mut(g, er)[1] |= (head as i32) & 0xFFFF;
            g.canvas.container_contents[slot as usize] &= MASK_HI;
            g.canvas.container_contents[slot as usize] |= (def2 as i32) & 0xFFFF;
            count += 1;
        }
    }

    // cols 17/18 — the two packed carried-item references. The low short selects
    // the instance table (2 objects, 3 category-2, 5 items); the high short is its row.
    for j in 0..2usize {
        let packed = g.canvas.npc_entities[index][17 + j];
        let kind = (packed & 0xFFFF) as i16 as i32;
        let item_ref = ((packed & MASK_HI) >> 16) as i16 as i32;
        if kind < 0 || item_ref < 0 {
            continue;
        }
        let def3 = if kind == 2 {
            (g.canvas.placement_objects[item_ref as usize][2] & 0xFFFF) as i16 as i32
        } else if kind == 3 {
            (g.canvas.placement_category_2[item_ref as usize][2] & 0xFFFF) as i16 as i32
        } else if kind == 5 {
            (g.canvas.placement_items[item_ref as usize][2] & 0xFFFF) as i16 as i32
        } else {
            -1
        };
        if def3 < 0 {
            continue;
        }
        let head = (g.canvas.container_contents[slot as usize] & 0xFFFF) as i16 as i32;
        let er = g.world.entities[def3 as usize];
        entity_row_mut(g, er)[1] &= MASK_HI;
        entity_row_mut(g, er)[1] |= head & 0xFFFF;
        g.canvas.container_contents[slot as usize] &= MASK_HI;
        g.canvas.container_contents[slot as usize] |= (def3 as i16 as i32) & 0xFFFF;
        count += 1;
    }

    // col 19 — a carried placement-object row.
    if g.canvas.npc_entities[index][19] > 0 {
        let object = g.canvas.npc_entities[index][19] as usize;
        let def4 = (g.canvas.placement_objects[object][2] & 0xFFFF) as i16 as i32;
        let head = (g.canvas.container_contents[slot as usize] & 0xFFFF) as i16 as i32;
        let er = g.world.entities[def4 as usize];
        entity_row_mut(g, er)[1] &= MASK_HI;
        entity_row_mut(g, er)[1] |= head & 0xFFFF;
        g.canvas.container_contents[slot as usize] &= MASK_HI;
        g.canvas.container_contents[slot as usize] |= def4 & 0xFFFF;
        count += 1;
    }

    // col 28 — materialize the creature's gold as a fresh placement-object row.
    if g.canvas.npc_entities[index][28] > 0 {
        let row = crate::canvas::free_instance_row(&g.canvas.placement_objects);
        g.canvas.placement_objects[row as usize][6] = g.canvas.npc_entities[index][28];
        for k in 0..2usize {
            let equip = g.canvas.npc_entities[index][14 + k];
            if equip >= 0 {
                let class = crate::npc::weapon_class(
                    g,
                    Some(&g.canvas.placement_category_0[equip as usize]),
                );
                if class == 2 {
                    g.canvas.placement_objects[row as usize][4] = 1;
                    break;
                } else if class == 3 {
                    g.canvas.placement_objects[row as usize][4] = 2;
                    break;
                }
            }
        }
        let def5 = (g.canvas.placement_objects[row as usize][2] & 0xFFFF) as i16 as i32;
        let head = (g.canvas.container_contents[slot as usize] & 0xFFFF) as i16 as i32;
        let er = g.world.entities[def5 as usize];
        entity_row_mut(g, er)[1] &= MASK_HI;
        entity_row_mut(g, er)[1] |= head & 0xFFFF;
        g.canvas.container_contents[slot as usize] &= MASK_HI;
        g.canvas.container_contents[slot as usize] |= def5 & 0xFFFF;
        count += 1;
    }

    g.canvas.npc_entities[index][17] &= MASK_HI;
    g.canvas.npc_entities[index][17] |= (slot as i16 as i32) & 0xFFFF;
    g.canvas.container_contents[slot as usize] &= 0xFFFF;
    g.canvas.container_contents[slot as usize] |= (count as i16 as i32).wrapping_shl(16) & MASK_HI;
}

/// `c.a:(IIIIZ)V` — `rebuild_occupancy_region`, the `build_level` TERRAIN staging
/// (increment 40-B, retiring the D29 `build_render_grid` no-op). Over the half-tile
/// cell window `[i2, i4) × [i3, i5)` of the ONE `c.S` occupancy/render grid
/// ([`GameCanvas::tile_render`](crate::game::GameCanvas::tile_render)), per cell:
///
/// 1. clear the occupancy bits 14–15 of the `+2` slot (`&= -49153`; the Java's
///    following `|= 0` is an identity, dropped as in [`build_vertical_runs`]);
/// 2. when `z2`, reset the resident world-object short (the `+2` slot's high 16
///    bits) to `-1` (`&= 65535; |= -65536` — no object on this cell);
/// 3. stamp the TERRAIN wall: an unwalkable base tile (`a.b[i7>>1][i6>>1]` with
///    bit `0x8000` clear or low byte `0xFF` — the same rule as [`tile_walkable`])
///    blocks all four of its sub-cells with `0x8000`;
/// 4. otherwise re-register the resident entities: build the cell's fixed-point
///    bbox in the `a.e:[I` scratch ([`crate::game::World::scratch_e`], obf-collision
///    distinct from `door_facing`), [`scan_entities`] (`a.a([II)I`) with the flag
///    mask `4144` (`0x1000|0x20|0x10`), and walk the returned temp list (col-1 HIGH
///    half): a `0x1000` blocker without the passable flag `0x8000` stamps `0x8000`
///    directly; a `0x20`/`0x10` entity without `0x8000` re-stamps its footprint via
///    [`register_in_occupancy_grid`] (`c.b([IZ)V`, `z2 = false`) unless the cell is
///    already fully blocked.
///
/// The faithful `S == null` early-return guards the un-rebuilt path. Its ONE
/// caller is `build_level`'s tail ([`finish_build_level`], progress 95) over the
/// whole map — verified against the bytecode (`javap`: the only `c.a:(IIIIZ)V`
/// invocation in the five classes). This is the pass that makes the live-built
/// world carry REAL terrain-collision data: [`can_occupy_tile`]
/// (`c.a:(IIIIZZ)Z`, the NPC move/A* gate) reads exactly these wall bits.
///
/// R8: index math via [`occupancy_index`] (`i7*a.r*2*3 + i6*3 + 2`, `wrapping_*`);
/// the `<< 11` cell bbox and the `(short)` next-link narrow (`as i16 as i32`).
/// Numeric shape `[imul×8, iadd, iadd, iand, …, ishl, ishl, iadd, ishl, ishl,
/// iadd, iand, …, ishr, i2s, iinc, iinc]` (bytecode-checked).
pub(crate) fn rebuild_occupancy_region(g: &mut Game, i2: i32, i3: i32, i4: i32, i5: i32, z2: bool) {
    if g.canvas.tile_render.is_empty() {
        return; // if (S == null) return;
    }
    let dim0 = g.world.dim0; // a.r
    let dim1 = g.world.dim1; // a.F
    let mut i2 = i2;
    let mut i3 = i3;
    let mut i4 = i4;
    let mut i5 = i5;
    if i2 < 0 {
        i2 = 0;
    }
    if i3 < 0 {
        i3 = 0;
    }
    if i4 > dim0.wrapping_mul(2) {
        i4 = dim0.wrapping_mul(2);
    }
    if i5 > dim1.wrapping_mul(2) {
        i5 = dim1.wrapping_mul(2);
    }
    let mut i6 = i2; // the cell column (bytecode local 5)
    while i6 < i4 {
        let mut i7 = i3; // the cell row (bytecode local 6)
        while i7 < i5 {
            let idx = occupancy_index(i7, i6, dim0); // (i7*a.r*2*3)+(i6*3)+2
            g.canvas.tile_render[idx] &= -49153; // clear bits 14-15 (then `|= 0`, an identity)
            if z2 {
                g.canvas.tile_render[idx] &= 65535;
                g.canvas.tile_render[idx] |= -65536; // resident world-object short = -1
            }
            let base = g.world.tile_map[(i7 >> 1) as usize][(i6 >> 1) as usize];
            if (base & 32768) == 0 || (base & 255) == 255 {
                // The unwalkable base tile blocks the sub-cell (the terrain wall).
                g.canvas.tile_render[idx] &= -49153;
                g.canvas.tile_render[idx] |= 32768;
            } else {
                // a.e[0]=i6<<11; a.e[2]=(i6<<11)+2048; a.e[1]=i7<<11; a.e[3]=(i7<<11)+2048
                g.world.scratch_e = [
                    i6.wrapping_shl(11),
                    i7.wrapping_shl(11),
                    i6.wrapping_shl(11).wrapping_add(2048),
                    i7.wrapping_shl(11).wrapping_add(2048),
                ];
                let e = g.world.scratch_e;
                let mut ia = scan_entities(g, &e, 4144); // a.a(a.e, 4144)
                while ia != -1 {
                    let er = g.world.entities[ia as usize];
                    let flags = entity_row(g, er)[3]; // a.d[i14][3]
                    if (flags & 4096) != 0 {
                        if (flags & 32768) == 0 {
                            g.canvas.tile_render[idx] &= -49153;
                            g.canvas.tile_render[idx] |= 32768;
                        }
                    } else if (g.canvas.tile_render[idx] & 49152) != 32768
                        && ((flags & 32) != 0 || (flags & 16) != 0)
                        && (flags & 32768) == 0
                    {
                        register_in_occupancy_grid(g, er, false); // b(a.d[i14], false)
                    }
                    // i14 = (short)((a.d[i14][1] & -65536) >> 16) — the temp-list next.
                    ia = ((entity_row(g, er)[1] & MASK_HI) >> 16) as i16 as i32;
                }
            }
            i7 = i7.wrapping_add(1);
        }
        i6 = i6.wrapping_add(1);
    }
}

/// `a.c:(III)V` — `load_map`. The map-load entry `b.run` calls. The guard, the
/// `w[11] != map` transition (with its slot-3 AUTOSAVE, G-28), the progress/`w[11]`
/// writes, and the `a.a()`/`a.q()` world/table resets are ported and RUNTIME-LIVE;
/// the pack read and the two post-build enqueues are the surviving boundaries. The
/// driver call ([`build_level`]) has a production caller. The clock feeds the
/// autosave's timestamp (D9).
pub fn load_map(g: &mut Game, n: i32, n2: i32, n3: i32, clock: &dyn Clock) {
    // if ((short)(c.w[12] & 0xFFFF)) <= 0 return;
    if ((g.canvas.player_state[12] & 0xFFFF) as i16) <= 0 {
        return;
    }
    // if (c.w[11] != n) { if (n == 14) c.w[0] = 2031633; c.e(3) (save_game, pop); }
    if g.canvas.player_state[11] != n {
        if n == 14 {
            g.canvas.player_state[0] = 2031633;
        }
        // The MAP-TRANSITION AUTOSAVE into slot 3 (`c.e:(I)Z` save_game, result
        // popped). Previously a boundary mislabeled "enter-loading state" (G-28) —
        // the callee has been ported since the save-wire increment.
        let _ = crate::campaign_save::save_game(g, 3, clock);
    }
    reset_world_nav_caches(g); // a.a()
    unload_world(g); // a.q()
    g.level_load_task.progress_percent = 0; // b.f96a = 0
    g.canvas.player_state[11] = n; // c.w[11] = n
    load_map_read_and_build(g, n, n2, n3, clock);
}

/// `load_map`'s `try { … } catch (Exception) { close }` body — RUNTIME-LIVE. Opens
/// the `"d"` pack from the resources map (D1: `getResourceAsStream("d")`), runs the
/// oracle-verified [`read_pack_header`] + [`read_map_section`] into `tile_map`
/// (`b = a(i2, dis)`), the selective dialogue cache ([`prefetch_dialogue_texts`],
/// `c.o`), and [`build_level`]. Any [`JavaError`] (missing `"d"` ⇒ the swallowed
/// `getResourceAsStream` NPE; a truncated pack ⇒ EOF; map not found ⇒ null grid)
/// models the Java `catch (Exception)`: the stream is closed (a no-op here) and the
/// partial state left in place (R10, no panic). The two post-build map-entry trigger
/// dispatches ([`load_map_enqueue`]) run after `build_level`'s `finish_build_level`
/// tail (so the conversation region is set before an opening cut-scene fires).
fn load_map_read_and_build(g: &mut Game, n: i32, n2: i32, n3: i32, clock: &dyn Clock) {
    // new DataInputStream(getResourceAsStream("d")): a missing "d" makes the stream
    // null and the first read NPEs — swallowed by the enclosing catch (D1).
    let Some(bytes) = g.shell.resources.get("d").cloned() else {
        return;
    };
    let mut dis = ByteSource::new(bytes);
    if read_pack_header(g, &mut dis).is_err() {
        return; // caught (close + leave partial state)
    }
    match read_map_section(g, n, &mut dis) {
        Ok(Some(grid)) => g.world.tile_map = grid, // b = a(i2, dis)
        Ok(None) => g.world.tile_map = Vec::new(), // map not found -> b = null
        Err(_) => return,                          // caught
    }
    g.level_load_task.progress_percent = 25; // b.f96a = 25
    prefetch_dialogue_texts(g); // c.o() — cache dialogue text referenced by scripts
    build_level(g, n2, n3); // c(i3, i4) -> reaches finish_build_level (tail boundary)
    load_map_enqueue(g, n2, n3, clock); // c.a(2,…); c.a(18,…) — the map-entry triggers
}

/// `c.o:()V` — `prefetch_dialogue_texts`: scan every placement script with the
/// retail opcode-width switch, insertion-sort its referenced packed text ids by
/// low-16 index, and cache only those raw slices from dialogue tables 1..3.
pub fn prefetch_dialogue_texts(g: &mut Game) {
    g.canvas.text_cache.clear();
    let mut ids = Vec::<i32>::new();
    for script in &g.canvas.placement_blobs {
        let mut cursor = 0i32;
        while cursor < script.len() as i32 {
            let opcode = script[cursor as usize];
            cursor = cursor.wrapping_add(1);
            match opcode {
                1 | 4 | 5 | 33 | 46 | 72 | 73 | 48 => {
                    cursor = cursor.wrapping_add(1);
                }
                2 => {
                    ids.push(read_dialogue_id(script, &mut cursor));
                    ids.push(read_dialogue_id(script, &mut cursor));
                    cursor = cursor.wrapping_add(1);
                }
                17 | 18 | 19 | 27 | 34 | 35 | 36 | 37 | 38 | 39 | 40 | 47 | 66 | 67 => {
                    cursor = cursor.wrapping_add(2);
                }
                20 | 21 | 22 | 41 | 44 | 45 | 81 => {
                    cursor = cursor.wrapping_add(4);
                }
                42 | 43 | 51 | 64 | 65 | 68 | 69 | 74 => {
                    cursor = cursor.wrapping_add(3);
                }
                49 | 53 => ids.push(read_dialogue_id(script, &mut cursor)),
                50 => {
                    cursor = cursor.wrapping_add(2);
                    ids.push(read_dialogue_id(script, &mut cursor));
                }
                54 | 75 => cursor = cursor.wrapping_add(5),
                55 => cursor = cursor.wrapping_add(6),
                80 => cursor = cursor.wrapping_add(8),
                _ => {}
            }
        }
    }

    let mut sort = 1i32;
    loop {
        if sort == 0 {
            sort = sort.wrapping_add(1);
        } else if sort >= ids.len() as i32 {
            break;
        } else {
            let current = ids[sort as usize];
            let previous = ids[sort.wrapping_sub(1) as usize];
            if current & 0xFFFF < previous & 0xFFFF {
                ids[sort.wrapping_sub(1) as usize] = current;
                ids[sort as usize] = previous;
                sort = sort.wrapping_sub(1);
            } else {
                sort = sort.wrapping_add(1);
            }
        }
    }

    for table in 0..3i32 {
        let _ = prefetch_dialogue_table(g, &ids, table);
    }
}

/// Read the next big-endian packed 24-bit text id from a script row.
fn read_dialogue_id(script: &[i8], cursor: &mut i32) -> i32 {
    let b0 = script[*cursor as usize] as i32;
    *cursor = cursor.wrapping_add(1);
    let b1 = script[*cursor as usize] as i32;
    *cursor = cursor.wrapping_add(1);
    let b2 = script[*cursor as usize] as i32;
    *cursor = cursor.wrapping_add(1);
    (b0.wrapping_shl(16) & 0xFF_0000)
        | (((b1.wrapping_shl(8) & 0xFF00) | (b2 & 0xFF)) as i16 as i32)
}

/// One iteration of `c.o`'s caught dialogue-table loader.
fn prefetch_dialogue_table(g: &mut Game, ids: &[i32], table: i32) -> Result<(), JavaError> {
    let path = format!(
        "/{}.{}.lng",
        g.shell.current_language_code,
        g.shell.language_table_names[table.wrapping_add(1) as usize]
    );
    let Some(mut stream) = crate::shell_resource::get_resource_stream(g, &path) else {
        return Ok(()); // println + continue; no state mutation
    };
    let available = stream.buf.len() as i32;
    let mut header = [0i8; 5];
    stream.read(&mut header, 0, 5); // ordinary read; count ignored
    g.canvas.text_encoding_mode = header[2];
    let count = ishl((header[4] as i32) & 0xFF, 8) | ((header[3] as i32) & 0xFF);
    let mut offsets = vec![0i32; count.wrapping_add(1) as usize];
    for index in 0..count.wrapping_add(1) {
        stream.read(&mut header, 0, 2); // ordinary read; count ignored
        offsets[index as usize] =
            (ishl((header[1] as i32) & 0xFF, 8) | ((header[0] as i32) & 0xFF)).wrapping_add(2);
    }
    let mut position = 5i32.wrapping_add(2i32.wrapping_mul(count.wrapping_add(1)));
    for &id in ids {
        let index = id & 0xFFFF;
        if ishr(id & 0xFF_0000, 16).wrapping_sub(1) == table && index >= 0 && index < count {
            let start = offsets[index as usize];
            let end = offsets[index.wrapping_add(1) as usize];
            if start >= position && end >= start && start >= 0 && end <= available {
                let mut raw = vec![0i8; end.wrapping_sub(start) as usize];
                stream.skip(start.wrapping_sub(position) as i64);
                stream.read(&mut raw, 0, end.wrapping_sub(start) as usize);
                position = end;
                g.canvas.text_cache.insert(id, raw);
            }
        }
    }
    Ok(())
}

/// `a.a:()V` — reset all ten World tile-navigation, generator, template, and
/// wilderness-party caches (`f72a`/`f73b`/`f74e`/`w`/`f75a`/`f76b`/`f91j`/
/// `f92i`/`f93m`/`f94g`). The trailing `System.gc()` is a host no-op (D7).
/// Runs first in `load_map`.
pub(crate) fn reset_world_nav_caches(g: &mut Game) {
    // Batch 9 completes the body: ALL ten targets are modeled now — the
    // generator grids/scratch (f72a/f73b/f74e/w), the d-pack templates
    // (f75a/f76b — the next wilderness re-preloads them), and the
    // wilderness-party tables (f91j/f92i/f93m/f94g). The old "unmodeled nav
    // caches" D28 note retires. System.gc() is a no-op (D7).
    g.world.gen_cells = Vec::new();
    g.world.gen_cells_swap = Vec::new();
    g.world.gen_tiles = Vec::new();
    g.world.gen_pick_scratch = Vec::new();
    g.world.template_grids = Vec::new();
    g.world.template_exits = Vec::new();
    g.world.party_kinds = Vec::new();
    g.world.party_group_sizes = Vec::new();
    g.world.party_candidate_counts = Vec::new();
    g.world.party_candidates = Vec::new();
}

/// `a.m:()V` — `roll_wilderness_party`: build the overworld-encounter party
/// tables from the creature defs. The KIND list (`party_kinds`): every def type
/// (col 27, < 5) whose level requirement (`col5 - 3 <= w[18]`) admits the
/// player, deduplicated (def 0's type backfills an empty list), Fisher-shuffled
/// with paired `HG.e(count)` draws; the kind count (`party_kind_count`) is 1,
/// +1 on a 1-in-5 roll past one kind, capped 2. Per kind: the candidate def
/// indices (`party_candidates`, same level filter, index 0 backfill), shuffled,
/// the candidate count capped 2 (`party_candidate_counts`), and the group size
/// (`party_group_sizes`) = `w[18]*5 / (avgCol5 + 1) + 1` clamped 3..6.
/// R8: `wrapping_*` + [`java_div`]; the leading `System.gc()` is a no-op (D7).
#[allow(clippy::manual_clamp)] // the retail two-if 3..6 clamp kept verbatim
pub fn roll_wilderness_party(g: &mut Game) {
    let n = g.canvas.npc_defs.len();
    g.world.party_kinds = vec![0i32; n]; // f91j = new int[f112a.length]
    g.world.party_group_sizes = vec![0i32; n]; // f92i
    g.world.party_candidate_counts = vec![0i32; n]; // f93m
    g.world.party_candidates = vec![vec![0i32; n]; 2]; // f94g = new int[2][..]
    let mut i2 = 0i32;
    for i3 in 0..n {
        if g.canvas.npc_defs[i3][5].wrapping_sub(3) <= g.canvas.player_state[18]
            && g.canvas.npc_defs[i3][27] < 5
        {
            let mut i4 = 0i32;
            while i4 < i2 && g.world.party_kinds[i4 as usize] != g.canvas.npc_defs[i3][27] {
                i4 += 1;
            }
            if i4 == i2 {
                let i5 = i2;
                i2 += 1;
                g.world.party_kinds[i5 as usize] = g.canvas.npc_defs[i3][27];
            }
        }
    }
    if i2 == 0 {
        let i6 = i2;
        i2 += 1;
        g.world.party_kinds[i6 as usize] = g.canvas.npc_defs[0][27];
    }
    for _ in 0..i2 {
        let ie = crate::shell_random::random_below(g, i2);
        let ie2 = crate::shell_random::random_below(g, i2);
        g.world.party_kinds.swap(ie as usize, ie2 as usize);
    }
    g.world.party_kind_count = 1; // f90a = 1
    if i2 > 1 && crate::shell_random::random_below(g, 5) == 0 {
        g.world.party_kind_count += 1;
    }
    if g.world.party_kind_count > 2 {
        g.world.party_kind_count = 2;
    }
    for i9 in 0..g.world.party_kind_count {
        let i10 = g.world.party_kinds[i9 as usize];
        let mut i11 = 0i32;
        for i12 in 0..n {
            if g.canvas.npc_defs[i12][27] == i10
                && g.canvas.npc_defs[i12][5].wrapping_sub(3) <= g.canvas.player_state[18]
            {
                let i13 = i11;
                i11 += 1;
                g.world.party_candidates[i9 as usize][i13 as usize] = i12 as i32;
            }
        }
        if i11 == 0 {
            let i14 = i11;
            i11 += 1;
            g.world.party_candidates[i9 as usize][i14 as usize] = 0;
        }
        for _ in 0..i11 {
            let ie3 = crate::shell_random::random_below(g, i11);
            let ie4 = crate::shell_random::random_below(g, i11);
            g.world.party_candidates[i9 as usize].swap(ie3 as usize, ie4 as usize);
        }
        let mut i11c = i11;
        if i11c > 2 {
            i11c = 2;
        }
        g.world.party_candidate_counts[i9 as usize] = i11c; // f93m[i9]
        let mut i17 = 0i32;
        for i18 in 0..i11c {
            i17 = i17.wrapping_add(
                g.canvas.npc_defs[g.world.party_candidates[i9 as usize][i18 as usize] as usize][5],
            );
        }
        // i19 = ((w[18] * 5) / (i17 / i11c + 1)) + 1, clamped 3..6.
        let mut i19 = gothic_jvm::java_div(
            g.canvas.player_state[18].wrapping_mul(5),
            gothic_jvm::java_div(i17, i11c).unwrap().wrapping_add(1),
        )
        .unwrap()
        .wrapping_add(1);
        if i19 < 3 {
            i19 = 3;
        }
        if i19 > 6 {
            i19 = 6;
        }
        g.world.party_group_sizes[i9 as usize] = i19; // f92i[i9]
    }
}

/// `a.q:()V` — `unload_world` (the ledger name; the batch-7 completion): the
/// eleven teardown callees over their now-modeled owners — clear_location_banner
/// (`c.J`), clear_quickslot_name (`c.c`), free_table_j (`c.F`),
/// free_effect_tables (`c.W`, the particle table included),
/// free_entity_spatial_grid (`a.i`), free_entity_table (`a.e`),
/// unload_transient_sprites (`c.G`), free_model_pages (`c.ab` — every model
/// slot whose F185D flag bit-1 is clear; the player slot 0 survives),
/// clear_target_plate (`c.O`), free_tile_buffer (`c.D`), and the text-cache
/// clear (`c.aa`, the packed-id/raw-byte cache) — then
/// the field-by-field nulls and flag resets. `System.gc()` is a no-op (D7).
pub(crate) fn unload_world(g: &mut Game) {
    clear_location_banner(g); // c.J()
    clear_quickslot_name(g); // c.c()
    free_table_j(g); // c.F()
    free_effect_tables(g); // c.W()
    free_entity_spatial_grid(g); // i()
    free_entity_table(g); // e()
    unload_transient_sprites(g); // c.G()
    free_model_pages(g); // c.ab()
    clear_target_plate(g); // c.O()
    free_tile_buffer(g); // c.D()
    clear_text_cache(g); // c.aa()
    g.world.dim0 = -1; // r = -1
    g.world.dim1 = -1; // F = -1
    g.world.tile_map = Vec::new(); // b = null (a.b tile grid)
    g.canvas.tile_render = Vec::new(); // c.S = null
    g.canvas.creature_aux = Vec::new(); // c.f123b
    g.canvas.npc_entities = Vec::new(); // c.q
    g.canvas.placement_category_0 = Vec::new(); // c.i
    g.canvas.placement_category_1 = Vec::new(); // c.n
    g.canvas.placement_objects = Vec::new(); // c.f115l
    g.canvas.placement_items = Vec::new(); // c.f116d
    g.canvas.placement_exits = Vec::new(); // c.f118x
    g.canvas.placement_category_2 = Vec::new(); // c.f121y
    g.canvas.placement_markers = Vec::new(); // c.f122f
    g.canvas.container_contents = Vec::new(); // c.Q = null
    g.world.tally_c = 0; // f57c = 0
    g.world.tally_e = 0; // E = 0
    g.canvas.placement_blobs = Vec::new(); // c.f199b
    g.canvas.trigger_table = Vec::new(); // c.f200t
    g.canvas.player_state[11] = -1; // c.w[11] = -1
    g.canvas.region_music_track = 3; // c.ad = 3
    g.canvas.in_conversation = false; // c.f221q = false
    g.canvas.in_message_box = false; // c.f206t = false
    for row in g.canvas.active_scripts.iter_mut() {
        row[0] = 0; // c.f201k[i][0] = 0
    }
    g.world.placement_item_count = 0; // j = 0
    g.canvas.sim_frozen = false; // c.f246s = false
    g.canvas.scripted_input_lock = false; // c.p = false
                                          // System.gc() — no-op (D7).
}

/// `c.J:()V` — `clear_location_banner`: `location_banner = null`.
fn clear_location_banner(g: &mut Game) {
    g.canvas.location_banner = None; // d = null
}

/// `c.c:()V` — `clear_quickslot_name`: `quickslot_info_text = null`.
fn clear_quickslot_name(g: &mut Game) {
    g.canvas.quickslot_info_text = None; // f145a = null
}

/// `c.F:()V` — `free_table_j`: `table_j = null` (the projectile table).
fn free_table_j(g: &mut Game) {
    g.canvas.table_j = Vec::new(); // j = null (A-1: empty Vec)
}

/// `c.W:()V` — `free_effect_tables`: null the temp-effect arena (`table_o`) and
/// its particle table (`effect_particles`).
fn free_effect_tables(g: &mut Game) {
    g.canvas.table_o = Vec::new(); // o = null
    g.canvas.effect_particles = Vec::new(); // b = null
}

/// `a.i:()V` — `free_entity_spatial_grid`: `entity_spatial_grid = null`.
fn free_entity_spatial_grid(g: &mut Game) {
    g.world.entity_spatial_grid = Vec::new(); // a = null
}

/// `a.e:()V` — `free_entity_table`: `entities = null` (the master entity table).
fn free_entity_table(g: &mut Game) {
    g.world.entities = Vec::new(); // d = null
}

/// `c.G:()V` — `unload_transient_sprites`. Zero the `sprite_load_flags`
/// (`f178j`) request bitmask, then evict the frame/region caches of every
/// non-persistent sprite: `f175b[(i*11)+9] & 2` (a `sprite_meta` keep bit) marks
/// a persistent sprite; the rest have their `sprite_frames` (`f177a`) and
/// `sprite_regions` (`f176c`) nulled. The tail nulls the loose-resource fallback
/// scratches `loose_png_bytes`/`loose_off_bytes` (`f183f`/`f184b`).
fn unload_transient_sprites(g: &mut Game) {
    for i3 in 0..g.canvas.sprite_load_flags.len() {
        g.canvas.sprite_load_flags[i3] = 0; // j[i3] = 0
    }
    for i3 in 0..g.canvas.sprite_frames.len() {
        if g.canvas.sprite_meta[i3 * 11 + 9] as i32 & 2 == 0 {
            g.canvas.sprite_frames[i3] = None; // f177a[i3] = null
            g.canvas.sprite_regions[i3] = None; // f176c[i3] = null
        }
    }
    g.canvas.loose_png_bytes = Vec::new(); // f183f = null (zero-capacity Vec tag)
    g.canvas.loose_off_bytes = Vec::new(); // f184b = null
}

/// `c.ab:()V` — `free_model_pages`: for each model slot whose `F185D` flag
/// column has bit 1 CLEAR (non-resident), free the slot's model. Retail nulls
/// the nine per-slot arrays (`b:[[[[B` geometry pages plus the image/anim/offset
/// companions); the Rust `models` owner collapses those into one `Option<Model>`
/// per slot (R4), so the free is one `None` store. `System.gc()` — no-op (D7).
fn free_model_pages(g: &mut Game) {
    for i2 in 0..g.canvas.models.len() {
        if (crate::model::F185D[i2 * 2 + 1] & 1) == 0 {
            g.canvas.models[i2] = None;
        }
    }
}

/// `c.O:()V` — `clear_target_plate`: `target_plate_text = null`.
fn clear_target_plate(g: &mut Game) {
    g.canvas.target_plate_text = None; // f146c = null
}

/// `c.D:()V` — `free_tile_buffer`: drop the camera tile buffer image and its
/// graphics handle.
fn free_tile_buffer(g: &mut Game) {
    g.canvas.tile_buffer = None; // a (Image) = null
    g.canvas.tile_buffer_gfx = None; // a (Graphics) = null
}

/// `c.aa:()V` — `clear_text_cache`: `text_cache.clear()`.
fn clear_text_cache(g: &mut Game) {
    g.canvas.text_cache.clear();
}

/// `load_map`'s two post-build canvas ops `c.a(2,…)` / `c.a(18,…)` —
/// [`crate::canvas::dispatch_trigger`] (`c.a:(IIIIIZ)Z`), the trigger-fire scan over
/// the trigger table (`f200t`) at the moment the new map finishes building. Faithful
/// to the recovered bytecode tail of `a`'s load method (offsets 143/153):
///
/// ```text
/// 143: c.a(2, 0, 0, 0, 0, true)      // the map-ENTRY (type-2) triggers, IMMEDIATE-run
/// 153: c.a(18, n2, n3, 0, 0, false)  // the INSIDE-area (type-18) triggers at the spawn
/// ```
///
/// The type-2 dispatch (`bl = true`) arms *and runs inline* every enabled type-2
/// trigger — the map-entry cut-scenes, spawns and the OPENING conversation the first
/// map plays on New Game (frame-oracle finding G-36). It runs after `build_level`'s
/// `finish_build_level`, so `compute_conversation_region` has already sized the
/// conversation region an opcode-50 `start_conversation` needs. The type-18 dispatch
/// (`bl = false`) only arms the "standing inside area" triggers for the state-6
/// `run_scripts` loop to pick up. Both were previously a collapsed no-op (the old
/// premise "nothing before `set_state(6)` reads their effect" is false under a running
/// loop: the state-6 `world_step` paints `in_conversation`/runs the armed slots).
fn load_map_enqueue(g: &mut Game, n2: i32, n3: i32, clock: &dyn Clock) {
    // c.a(2, 0, 0, 0, 0, true) — fire (and inline-run) the map-entry triggers.
    let _ = crate::canvas::dispatch_trigger(g, 2, 0, 0, 0, 0, true, clock);
    // c.a(18, n2, n3, 0, 0, false) — arm the inside-area triggers at the spawn tile.
    let _ = crate::canvas::dispatch_trigger(g, 18, n2, n3, 0, 0, false, clock);
}

// try_load_map / map_exists — the procedural overworld generator, PORTED batch 9
// into [`crate::worldgen`] (the boundary pair retired).

#[cfg(test)]
mod tests {
    use super::*;
    use crate::class_init::class_init_all;

    /// Build a synthetic `d`-style header + one map body and check the loader
    /// walks the directory, decodes the tile table, and consumes the header
    /// byte-exactly. Authored bytes (no game data), independent of `_originals`.
    fn push_u16(out: &mut Vec<i8>, v: u16) {
        out.push((v >> 8) as i8);
        out.push(v as i8);
    }

    /// One header section `[i16 len][i16 count][records]` with `count` = 0 (empty),
    /// so the parser allocates a zero-row table and reads no rows.
    fn empty_section(out: &mut Vec<i8>) {
        push_u16(out, 2); // len (only the count field)
        push_u16(out, 0); // count
    }

    fn raw_one_plane_map(w: u16, h: u16) -> Vec<i8> {
        let mut body = Vec::new();
        push_u16(&mut body, w); // dim0
        push_u16(&mut body, h); // dim1
        body.push(1); // plane_count
        push_u16(&mut body, w); // width
        push_u16(&mut body, h); // height
        body.push(7); // flag
        body.push(0); // encoding 0 = raw
        for i in 0..(w as usize * h as usize) {
            body.push((i & 0x7F) as i8); // lo
            body.push(0); // hi
        }
        // The ten placement sub-tables (read_placement_tables) after the tile
        // table: an all-empty body is ten zero count bytes (each parser reads a
        // zero count and builds no records), consumed to the section boundary.
        body.extend_from_slice(&[0i8; 10]);
        body
    }

    /// Build the resource layout consumed by `c.o`: two-byte file size, mode,
    /// little-endian count, count+1 little-endian absolute-minus-two offsets,
    /// then the raw string payloads.
    fn dialogue_lng(mode: i8, strings: &[&[i8]]) -> Vec<i8> {
        let data_start = 5usize + 2 * (strings.len() + 1);
        let total = data_start + strings.iter().map(|s| s.len()).sum::<usize>();
        let mut out = Vec::with_capacity(total);
        out.push(total as i8);
        out.push((total >> 8) as i8);
        out.push(mode);
        out.push(strings.len() as i8);
        out.push((strings.len() >> 8) as i8);
        let mut position = data_start;
        for raw in strings {
            let stored = position - 2;
            out.push(stored as i8);
            out.push((stored >> 8) as i8);
            position += raw.len();
        }
        let stored = position - 2;
        out.push(stored as i8);
        out.push((stored >> 8) as i8);
        for raw in strings {
            out.extend_from_slice(raw);
        }
        out
    }

    #[test]
    fn dialogue_prefetch_caches_only_referenced_raw_strings() {
        let mut g = Game::default();
        class_init_all(&mut g);
        g.shell.current_language_code = "EN".to_string();
        // opcode 49 carries one packed id: table selector 1, string index 1.
        g.canvas.placement_blobs = vec![vec![49, 1, 0, 1]];
        g.shell.resources.insert(
            "/EN.DIALOGUE_INITRIA.lng".to_string(),
            dialogue_lng(2, &[&[-64i8], &[b'O' as i8, b'K' as i8]]),
        );

        prefetch_dialogue_texts(&mut g);

        assert!(!g.canvas.text_cache.contains_key(&0x01_0000));
        assert_eq!(
            g.canvas.text_cache.get(&0x01_0001),
            Some(&vec![b'O' as i8, b'K' as i8])
        );
        assert_eq!(crate::canvas::dialogue_text(&mut g, 0x01_0001), "OK");
    }

    fn occupancy_probe_game() -> Game {
        let mut g = Game::default();
        g.world.dim0 = 2;
        g.world.dim1 = 2;
        g.canvas.tile_render = vec![0i32; 2 * 2 * 2 * 2 * 3];
        g.canvas.npc_entities = vec![vec![0i32; 25], vec![0i32; 25]];
        g
    }

    #[test]
    fn can_occupy_tile_rejects_bounds_and_both_blocker_classes() {
        let mut g = occupancy_probe_game();
        assert!(!can_occupy_tile(&mut g, 0, 0, -1, 0, false, false));
        assert!(can_occupy_tile(&mut g, 0, 0, 0, 0, false, false));
        let idx = occupancy_index(0, 0, g.world.dim0);
        g.canvas.tile_render[idx] = 0x8000;
        assert!(!can_occupy_tile(&mut g, 0, 0, 0, 0, false, false));
        g.canvas.tile_render[idx] = 0x4000;
        assert!(!can_occupy_tile(&mut g, 0, 0, 0, 0, false, false));
    }

    #[test]
    fn can_occupy_tile_strictly_sweeps_the_descriptor_footprint() {
        let mut g = occupancy_probe_game();
        g.canvas.npc_entities[0][3] = 32;
        g.canvas.npc_entities[0][11] = 0;
        // bbox low-x span = (2048-0)>>11 = one extra half-tile cell.
        g.canvas.npc_defs = vec![vec![0, 0, 0, 2048]];
        let adjacent = occupancy_index(0, 1, g.world.dim0);
        g.canvas.tile_render[adjacent] = 0x8000;
        assert!(!can_occupy_tile(&mut g, 0, 0, 0, 0, true, false));
        g.canvas.tile_render[adjacent] = 0;
        assert!(can_occupy_tile(&mut g, 0, 0, 0, 0, true, false));
    }

    #[test]
    fn can_occupy_tile_preserves_the_resident_priority_tie_rule() {
        let mut g = occupancy_probe_game();
        g.canvas.npc_entities[1][24] = 2;
        // resident id 1 in bits 16..23; order byte 5 in bits 24..31 => priority 3.
        let idx = occupancy_index(0, 0, g.world.dim0);
        g.canvas.tile_render[idx] = (5 << 24) | (1 << 16);
        assert!(!can_occupy_tile(&mut g, 0, 3, 0, 0, false, true));
        assert!(can_occupy_tile(&mut g, 0, 4, 0, 0, false, true));
        assert!(can_occupy_tile(&mut g, 1, 3, 0, 0, false, true));
    }

    #[test]
    fn read_map_section_walks_to_the_target_tile_table() {
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.player_state = vec![0i32; 55];

        // Header: nine empty sections. Then directory: reserved, map_count=2,
        // two map bodies (each [len][body]); we target map 1.
        let mut blob: Vec<i8> = Vec::new();
        for _ in 0..9 {
            empty_section(&mut blob);
        }
        push_u16(&mut blob, 0xBEEF); // reserved
        push_u16(&mut blob, 2); // map_count
        let m0 = raw_one_plane_map(2, 2);
        let m1 = raw_one_plane_map(2, 3);
        push_u16(&mut blob, m0.len() as u16);
        blob.extend_from_slice(&m0);
        push_u16(&mut blob, m1.len() as u16);
        blob.extend_from_slice(&m1);

        let mut dis = ByteSource::new(blob);
        read_pack_header(&mut g, &mut dis).unwrap();
        // Every empty section allocated a zero-row table (present, not skipped).
        assert!(g.canvas.npc_defs.is_empty());
        assert_eq!(g.canvas.def_g_count_type0, 0);

        let grid = read_map_section(&mut g, 1, &mut dis).unwrap().unwrap();
        // map 1 is 2 wide x 3 tall, ascending cells across row-major order.
        assert_eq!(grid.len(), 3);
        assert_eq!(grid[0], vec![0, 1]);
        assert_eq!(grid[2], vec![4, 5]);
        // A target past the directory is None.
        let mut dis2 = ByteSource::new({
            let mut b: Vec<i8> = Vec::new();
            for _ in 0..9 {
                empty_section(&mut b);
            }
            push_u16(&mut b, 0);
            push_u16(&mut b, 1);
            let mm = raw_one_plane_map(1, 1);
            push_u16(&mut b, mm.len() as u16);
            b.extend_from_slice(&mm);
            b
        });
        let mut g2 = Game::default();
        class_init_all(&mut g2);
        g2.canvas.player_state = vec![0i32; 55];
        read_pack_header(&mut g2, &mut dis2).unwrap();
        assert!(read_map_section(&mut g2, 5, &mut dis2).unwrap().is_none());
    }

    #[test]
    fn read_packed_int_table_rejects_unknown_encoding() {
        // R10: the encoding switch is a closed set {0,1}; 2 throws.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.player_state = vec![0i32; 55];
        let mut body: Vec<i8> = Vec::new();
        push_u16(&mut body, 1); // width
        push_u16(&mut body, 1); // height
        body.push(0); // flag
        body.push(2); // encoding 2 = invalid
        let mut dis = ByteSource::new(body);
        assert!(read_packed_int_table(&mut g, &mut dis, 0, None, false).is_err());
    }

    #[test]
    fn load_map_early_returns_when_slot12_low_short_nonpositive() {
        // The faithful guard: (short)(c.w[12] & 0xFFFF) <= 0 returns immediately,
        // never reaching the c-simulation boundary.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.player_state = vec![0i32; 55];
        g.canvas.player_state[12] = 0; // low short 0 <= 0
        load_map(&mut g, 3, 10, 20, &gothic_jvm::VirtualClock::new(0)); // must not panic
    }

    #[test]
    fn load_map_transition_writes_the_slot_3_autosave() {
        // R3 control: a positive slot-12 low short proves the guard has teeth —
        // with the map slot (w[11]=0) differing from the requested map (3), the
        // transition arm runs the slot-3 AUTOSAVE (`c.e(3)` save_game, G-28: it
        // was mislabeled an "enter-loading state" boundary) before the world
        // teardown and the (missing-"d") pack read, which fails soft.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.player_state = vec![0i32; 55];
        g.canvas.player_state[12] = 1; // low short 1 > 0
        load_map(&mut g, 3, 10, 20, &gothic_jvm::VirtualClock::new(777));
        assert_eq!(
            g.canvas.save_time_slot3, 777,
            "the map transition stamps the slot-3 autosave timestamp"
        );
        assert_eq!(
            g.canvas.player_state[11], 3,
            "the map slot advances after the save"
        );
    }

    /// A minimal 4×4 world with one `0x100` (def_r) object linked at tile (1, 2).
    /// Returns the game ready for a pick/probe over the ONE `npc_entities` owner.
    fn world_with_one_def_r_object(name_id: i32) -> Game {
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.player_state = vec![0i32; 55];
        g.world.dim0 = 8;
        g.world.dim1 = 8;
        g.world.entity_spatial_grid = vec![vec![-1i32; 8]; 8];
        let mut row = vec![0i32; 32];
        row[3] = 0x100; // def_r region-object flag
        row[4] = 0; // def_r[0]
        row[1] = -1; // spatial-grid list terminator (col1 low = 0xFFFF)
        g.canvas.npc_entities = vec![row];
        g.world.entities = vec![EntityRef {
            src: EntitySource::Npc,
            row: 0,
        }];
        g.canvas.def_r = vec![vec![name_id, 0, 0, 0, 0]]; // def_r[0][0] = name id
        g
    }

    #[test]
    fn pick_object_at_tile_resolves_a_def_r_object_and_sets_the_probe_key() {
        let mut g = world_with_one_def_r_object(42);
        g.world.entity_spatial_grid[2][1] = 0; // head at (x=1, y=2) = running index 0

        let picked = pick_object_at_tile(&mut g, 1, 2);
        assert_eq!(
            picked.as_ref().map(|r| r[0]),
            Some(42),
            "pick did not return def_r[0]"
        );
        assert_eq!(
            g.canvas.interaction_target_id, 0,
            "ai not set to the entity index"
        );
        assert_eq!(
            g.canvas.pick_object_kind, 0,
            "b not set to 0 for the def_r branch"
        );
        assert_eq!(
            g.canvas.pick_object_style, 3,
            "V not set to 3 for the def_r branch"
        );

        // An out-of-list / empty tile picks nothing (returns None).
        assert!(
            pick_object_at_tile(&mut g, 0, 0).is_none(),
            "an empty tile must pick nothing"
        );
        // Out of bounds is also None (and never indexes the grid).
        assert!(
            pick_object_at_tile(&mut g, -1, 2).is_none(),
            "an out-of-bounds tile must pick nothing"
        );
    }

    #[test]
    fn pick_object_at_tile_reads_the_creature_containers_own_col_17_not_the_resolver() {
        // G-160 regression: a creature CONTAINER (flags 0x20, col-13 bit 2 set) reads its
        // c.Q slot from the ENTITY row's OWN col 17 — the bytecode `a.d[idx][17] & 0xFFFF`
        // -> i2s, with NO call to `a.a:(I[I)I`. It does NOT go through
        // resolve_container_slot_base (that is the chest-DOOR type-8 pick, G-21, which reads
        // npc_entities[source][17]). This scenario makes the two DISAGREE: the creature's
        // own col 17 points at a STOCKED slot (picks), while the resolver's source-def slot
        // is EMPTY (would not pick), so a successful pick proves the faithful col-17 read.
        let mut g = Game::default();
        g.world.dim0 = 8;
        g.world.dim1 = 8;
        g.world.entity_spatial_grid = vec![vec![-1i32; 8]; 8];

        // The creature-container (row 0): flag 0x20, container bit (col13 & 2), col-2 high = 1
        // (its SOURCE def is row 1, what the resolver would use), its OWN col 17 = 0.
        let mut creature = vec![0i32; 32];
        creature[3] = 0x20; // creature flag
        creature[13] = 2; // container bit
        creature[2] = 1 << 16; // col-2 high = source def index 1 (the resolver's source)
        creature[17] = 0; // the entity's OWN built slot = 0 (the faithful read)
        creature[11] = 0; // npc_defs[0]
        creature[1] = -1; // spatial-grid list terminator
                          // The SOURCE row (row 1): its col 17 points at a DIFFERENT, empty slot.
        let mut source = vec![0i32; 32];
        source[17] = 1; // resolve_container_slot_base -> npc_entities[1][17] = slot 1 (EMPTY)
        source[11] = 0; // entity_def_type_is_hostile reads npc_defs[source[11]][27]
        g.canvas.npc_entities = vec![creature, source];
        g.canvas.npc_defs = vec![vec![0i32; 32]]; // npc_defs[0][27] = 0 => not hostile

        g.world.entities = vec![
            EntityRef {
                src: EntitySource::Npc,
                row: 0,
            },
            EntityRef {
                src: EntitySource::Npc,
                row: 1,
            },
        ];
        // slot 0 (the creature's own col 17) is STOCKED; slot 1 (the resolver's) is EMPTY.
        g.canvas.container_contents = vec![1 << 16, 0];
        g.world.entity_spatial_grid[2][1] = 0; // creature at (x=1, y=2)

        // Faithful col-17 read -> c.Q[0] hi = 1 > 0 -> picks. The resolver would read
        // c.Q[1] hi = 0 -> no pick, so a pick proves the entity's own col 17 was used.
        let picked = pick_object_at_tile(&mut g, 1, 2);
        assert!(
            picked.is_some(),
            "the creature-container must pick via its own col-17 slot"
        );
        assert_eq!(g.canvas.pick_object_kind, 7, "container pick kind");
        assert_eq!(
            g.canvas.interaction_target_id, 0,
            "target = the creature entity"
        );
    }

    #[test]
    fn probe_interaction_targets_the_object_in_the_neighbourhood() {
        let mut g = world_with_one_def_r_object(7);
        // Object at the player's own tile (4, 4); player facing 0.
        g.world.entity_spatial_grid[4][4] = 0;
        g.canvas.player_state[30] = 0;
        g.canvas.interaction_target_id = -5; // a DIFFERENT prior target ⇒ change detected

        probe_interaction(&mut g, 4, 4);

        assert_eq!(
            g.canvas.interaction_target_id, 0,
            "the probe did not target the object under it"
        );
        assert_eq!(
            g.canvas.pick_object_kind, 0,
            "the probe key `b` was not taken from the picked object"
        );
        assert!(
            g.canvas.tooltip_text.is_some(),
            "the probe did not rebuild the tooltip on the target change"
        );

        // Re-running with the SAME target already latched is a no-op change: the
        // tooltip is not rebuilt (cleared here first to prove it stays cleared).
        g.canvas.tooltip_text = None;
        probe_interaction(&mut g, 4, 4);
        assert!(
            g.canvas.tooltip_text.is_none(),
            "an unchanged probe key must NOT rebuild the tooltip"
        );
    }

    #[test]
    fn pick_skips_a_narrow_non_creature_row_without_reading_col13() {
        // G-20: the container col-13 reads live INSIDE the creature (0x20) gate —
        // Java's `break block22` skips them for every non-creature row. The
        // narrow placement tables (9/11 cols) never reach col 13 in retail; the
        // un-nested port read row[13] on them and panicked on the first live
        // probe over a mixed tile list.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.player_state = vec![0i32; 55];
        g.world.dim0 = 8;
        g.world.dim1 = 8;
        g.world.entity_spatial_grid = vec![vec![-1i32; 8]; 8];
        let mut exit = vec![0i32; 11]; // an 11-wide EXIT row, no pickable flags
        exit[1] = -1; // list terminator
        g.canvas.placement_exits = vec![exit];
        g.world.entities = vec![EntityRef {
            src: EntitySource::Exit,
            row: 0,
        }];
        g.world.entity_spatial_grid[2][1] = 0;
        assert!(
            pick_object_at_tile(&mut g, 1, 2).is_none(),
            "a flagless narrow row picks nothing (and must not read col 13)"
        );
    }

    #[test]
    fn probe_tooltip_stack_prefix_keeps_the_retail_space() {
        // G-18: the count separator is c's constant #793 "x " WITH a trailing
        // space — the retail tooltip reads "5x <name>", and the port had
        // rendered "5x<name>".
        let mut g = world_with_one_def_r_object(7);
        g.canvas.npc_entities[0][6] = 5; // a stack of 5 (col 6 > 1)
        g.world.entity_spatial_grid[4][4] = 0;
        g.canvas.player_state[30] = 0;
        g.canvas.interaction_target_id = -5;

        probe_interaction(&mut g, 4, 4);

        let tip = g.canvas.tooltip_text.clone().expect("tooltip rebuilt");
        assert!(
            tip.starts_with("5x "),
            "the stack prefix must keep retail's trailing space (got {tip:?})"
        );
    }

    /// A minimal world with one `0x20` creature (index 0) whose def bbox spans a 2×1
    /// occupancy footprint, an allocated `c.S` grid, and one patrol waypoint at `(1, 2)`.
    fn world_with_patrol_creature() -> Game {
        let mut g = Game::default();
        class_init_all(&mut g);
        g.world.dim0 = 4;
        g.world.dim1 = 4;
        g.canvas.tile_render = vec![0i32; (4 * 2) * (4 * 2) * 3]; // c.S allocated
        let mut row = vec![0i32; 32];
        row[3] = 0x20; // movable creature (⇒ entity_descriptor → npc_defs)
        row[11] = 0; // npc_defs[0]
        g.canvas.npc_entities = vec![row];
        // def bbox: col2 origin 0, col3 far 0x800 ⇒ width (0x800>>11)=1, height 0.
        g.canvas.npc_defs = vec![vec![0, 0, 0, 0x800, 0]];
        // one waypoint packed (x=1, y=2)
        g.canvas.creature_aux = vec![vec![1 | (2 << 16)]];
        g
    }

    #[test]
    fn commit_patrol_path_stamps_the_creatures_footprint_cells() {
        let mut g = world_with_patrol_creature();
        // The 2×1 footprint at waypoint (1,2) covers cells (i8=1,i7=2) and (i8=2,i7=2).
        let own = occupancy_index(2, 1, 4); // this creature (occ == i0 == 0)
        let other = occupancy_index(2, 2, 4); // occupied by a DIFFERENT creature (99)
        g.canvas.tile_render[other] = 99 << 16; // occ high byte = 99 != 0

        commit_patrol_path(&mut g, 0);

        assert_eq!(
            g.canvas.tile_render[own], 0xFFFF_0000u32 as i32,
            "the creature's own footprint cell was not marked with the patrol high 0xFFFF"
        );
        assert_eq!(
            g.canvas.tile_render[other],
            99 << 16,
            "a cell occupied by a DIFFERENT creature (occ != i0) must be left untouched"
        );
    }

    #[test]
    fn commit_patrol_path_is_a_noop_for_a_null_patrol_row() {
        let mut g = world_with_patrol_creature();
        g.canvas.creature_aux = vec![Vec::new()]; // f123b[0] == null
        let own = occupancy_index(2, 1, 4);
        commit_patrol_path(&mut g, 0);
        assert_eq!(
            g.canvas.tile_render[own], 0,
            "a null/empty patrol row must stamp nothing"
        );
    }

    #[test]
    fn load_map_runs_resets_then_swallows_a_missing_pack() {
        // Past the guard with the map slot already == the requested map (so the
        // enter-loading-state boundary is skipped), load_map runs the resets and the
        // w[11] write, then opens "d". With no "d" resource the getResourceAsStream
        // NPE is swallowed (D1) and load_map returns WITHOUT panicking, leaving the
        // reset state — proof the reset + read-and-build path is runtime-live.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.player_state = vec![0i32; 55];
        g.canvas.player_state[12] = 1; // past the guard
        g.canvas.player_state[11] = 3; // == requested map -> skip enter-loading-state
                                       // Seed some level state the reset must clear.
        g.canvas.npc_entities = vec![vec![0i32; 32]];
        g.world.dim0 = 8;
        g.canvas.region_music_track = 1;
        assert!(!g.shell.resources.contains_key("d"));

        load_map(&mut g, 3, 10, 20, &gothic_jvm::VirtualClock::new(0)); // must not panic (missing "d" swallowed)

        // The reset ran: dims cleared, the seeded table cleared, region music = 3.
        assert_eq!(g.world.dim0, -1);
        assert!(g.canvas.npc_entities.is_empty());
        assert_eq!(g.canvas.region_music_track, 3);
    }

    /// Build a small world (dim 4x4) from a synthetic player + one creature + one
    /// exit + one object, then assert the master entity table `a.d` composition and
    /// the `f59a` spatial-grid registration. Hermetic — no `_originals`.
    fn setup_small_world() -> Game {
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.player_state = vec![0i32; 55];
        g.world.dim0 = 4; // a.r
        g.world.dim1 = 4; // a.F
                          // One creature at tile (1, 2): bit-8 movable, position via cols 4/5.
        let mut npc = vec![0i32; 32];
        npc[4] = 1 << 12; // fixed-point x -> tile 1
        npc[5] = 2 << 12; // fixed-point y -> tile 2
        npc[14] = -1; // unarmed: no main-hand weapon (c.e's armed-weapon read skips)
        npc[15] = -1; // unarmed: no off-hand weapon
        g.canvas.npc_entities = vec![npc];
        // A backing 30-col creature-def row (col 11 = 0) so the finish_build_level NPC
        // init (`c.e`) resolves `npc_defs[col11][29]` and the descriptor, as a real build
        // (which decodes the def table) always has.
        g.canvas.npc_defs = vec![vec![0i32; 30]];
        // The persistent per-map masks `c.e` reads (map 0): `c.f125s`
        // (enemies_killed_mask, the killed-spawn continue) and `c.K` (level_bitmask_k, the
        // quest-collected bitmask). A real build allocates these before `read_map_section`.
        g.canvas.enemies_killed_mask = vec![0i32; 1];
        g.canvas.level_bitmask_k = vec![0i32; 1];
        // One exit at tile (3, 0): static, position via col 0 (no bit 8).
        let mut exit = vec![0i32; 11];
        exit[0] = pack_lo_hi(3, 0);
        g.canvas.placement_exits = vec![exit];
        // One object at tile (0, 1): static, position via col 0.
        let mut obj = vec![0i32; 7];
        obj[0] = pack_lo_hi(0, 1);
        g.canvas.placement_objects = vec![obj];
        g
    }

    #[test]
    fn build_entity_table_composes_and_registers() {
        let mut g = setup_small_world();
        alloc_entity_spatial_grid(&mut g); // a.f()
        build_entity_table(&mut g); // a.o()

        // a.d = player + npc + exit + object, in build order.
        assert_eq!(g.world.entities.len(), 4);
        assert_eq!(g.world.entities[0].src, EntitySource::Player);
        assert_eq!(g.world.entities[1].src, EntitySource::Npc);
        assert_eq!(g.world.entities[2].src, EntitySource::Exit);
        assert_eq!(g.world.entities[3].src, EntitySource::Object);

        // Player (d[0]): col2 = 0, col3 base 16|4|8=28 plus the link bit 2 -> 30.
        assert_eq!(g.canvas.player_state[2], 0);
        assert_eq!(g.canvas.player_state[3], 28 | 2);

        // Creature row (running index 1, source row 0): col2 = pack_lo_hi(1,0) = 1,
        // col1 reset to -1 (old head was -1), col3 = 32|8|4 plus link 2 = 46, and
        // its position col0 rewritten to the placed tile (1, 2).
        let npc = &g.canvas.npc_entities[0];
        assert_eq!(npc[2], 1);
        assert_eq!(npc[1], -1);
        assert_eq!(npc[3], 32 | 8 | 4 | 2);
        assert_eq!(npc[0], pack_lo_hi(1, 2));

        // Exit (running index 2): flag 4096 plus link 2; stays at tile (3, 0).
        let exit = &g.canvas.placement_exits[0];
        assert_eq!(exit[2], pack_lo_hi(2, 0));
        assert_eq!(exit[3], 4096 | 2);
        assert_eq!(exit[0], pack_lo_hi(3, 0));

        // f59a spatial grid: each entity registered at its tile as the list head
        // (the running index into a.d). Player at (0,0)=0, npc at (1,2)=1, exit at
        // (3,0)=2, object at (0,1)=3.
        assert_eq!(g.world.entity_spatial_grid[0][0], 0);
        assert_eq!(g.world.entity_spatial_grid[2][1], 1);
        assert_eq!(g.world.entity_spatial_grid[0][3], 2);
        assert_eq!(g.world.entity_spatial_grid[1][0], 3);
    }

    #[test]
    fn build_entity_table_links_two_entities_in_one_cell() {
        // R3 control: two creatures on the SAME tile thread a linked list — the
        // second becomes the head and its col-1 low half points at the first.
        let mut g = setup_small_world();
        let mut npc2 = vec![0i32; 32];
        npc2[4] = 1 << 12; // same tile (1, 2) as the first creature
        npc2[5] = 2 << 12;
        g.canvas.npc_entities.push(npc2);
        alloc_entity_spatial_grid(&mut g);
        build_entity_table(&mut g);

        // Two creatures now precede the exit/object; entities: player, npc0, npc1,
        // exit, object. npc0 runs at index 1, npc1 at index 2.
        assert_eq!(g.world.entities.len(), 5);
        // The head of tile (1,2) is the LAST-registered creature (running index 2);
        // its col-1 low half links back to the first (running index 1).
        assert_eq!(g.world.entity_spatial_grid[2][1], 2);
        assert_eq!(g.canvas.npc_entities[1][1] & 0xFFFF, 1);
        // The first creature's col-1 low half is the prior head (-1 -> 0xFFFF).
        assert_eq!(g.canvas.npc_entities[0][1] & 0xFFFF, 0xFFFF);
    }

    #[test]
    fn build_entity_table_skips_out_of_bounds_and_level_tables() {
        // Control: an entity whose tile is out of bounds is composed into a.d but
        // NOT linked (no bit 2, f59a untouched); the c.j/c.o/c.f244v level tables
        // (flag 0x10000) are skipped by the registration entirely.
        let mut g = setup_small_world();
        // Move the creature off the grid (tile (9, 9), dim 4x4).
        g.canvas.npc_entities[0][4] = 9 << 12;
        g.canvas.npc_entities[0][5] = 9 << 12;
        // A c.o row (level-build table) carries the 0x10000 skip flag.
        g.canvas.table_o = vec![vec![0i32; 8]];
        alloc_entity_spatial_grid(&mut g);
        build_entity_table(&mut g);

        // Present in a.d (player, npc, exit, object, table_o row).
        assert_eq!(g.world.entities.len(), 5);
        assert_eq!(g.world.entities[4].src, EntitySource::TableO);
        // The out-of-bounds creature is unlinked: no bit 2, col0 packed but no head.
        assert_eq!(g.canvas.npc_entities[0][3] & 2, 0);
        assert_eq!(g.canvas.npc_entities[0][0], pack_lo_hi(9, 9));
        // The table_o row is skipped (0x10000 set, never registered -> no bit 2).
        assert_eq!(g.canvas.table_o[0][3] & 2, 0);
        assert_eq!(g.canvas.table_o[0][3] & 0x10000, 0x10000);
        // f59a has ONLY player/exit/object heads; tile (1,2) stayed empty.
        assert_eq!(g.world.entity_spatial_grid[2][1], -1);
    }

    /// A `c.S` occupancy grid sized exactly as `build_level` allocates it
    /// (`dim1*2 * dim0*2 * 3`), all zero.
    fn alloc_occupancy_grid(g: &mut Game) {
        let len = (g.world.dim1 * 2 * g.world.dim0 * 2 * 3) as usize;
        g.canvas.tile_render = vec![0i32; len];
    }

    /// The col-2 occupancy slot for grid cell (row, col).
    fn occ(g: &Game, row: i32, col: i32) -> i32 {
        g.canvas.tile_render[occupancy_index(row, col, g.world.dim0)]
    }

    #[test]
    fn register_in_occupancy_grid_empty_when_c_s_null() {
        // Faithful S == null early-return: no grid, no panic, nothing stamped.
        let mut g = setup_small_world();
        assert!(g.canvas.tile_render.is_empty());
        let er = EntityRef {
            src: EntitySource::Npc,
            row: 0,
        };
        register_in_occupancy_grid(&mut g, er, false); // must not panic
        assert!(g.canvas.tile_render.is_empty());
    }

    #[test]
    fn register_in_occupancy_grid_stamps_movable_bbox_footprint() {
        // A movable creature (bit 0x20, the flag build_entity_table gives Npc rows)
        // whose def bbox origin (col 2) is 0 and extent (col 3) is one grid cell
        // wide in each axis: the anchor at fixed-point (4096, 2048) resolves to
        // occupancy tile (2, 1) and the bbox scales the footprint to a 2×2 block.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.world.dim0 = 4; // a.r
        g.world.dim1 = 4; // a.F
        alloc_occupancy_grid(&mut g);
        // Def row 0: bbox origin (0,0), extent (2048, 2048).
        let mut def = vec![0i32; 30];
        def[2] = pack_lo_hi(0, 0);
        def[3] = pack_lo_hi(2048, 2048);
        g.canvas.npc_defs = vec![def];
        let mut npc = vec![0i32; 32];
        npc[3] = 32; // bit 0x20 movable (no 0x10, no 0x8000)
        npc[11] = 0; // def index
        npc[4] = 4096; // fixed-point x -> occupancy tile col 2
        npc[5] = 2048; // fixed-point y -> occupancy tile row 1
        g.canvas.npc_entities = vec![npc];

        // Pre-block one cell inside the footprint (col2 & 0xC000 == 0x8000) — it must
        // be skipped by the movable write (the `!= 32768` guard).
        let blocked = occupancy_index(1, 3, g.world.dim0);
        g.canvas.tile_render[blocked] = 32768;

        let er = EntityRef {
            src: EntitySource::Npc,
            row: 0,
        };
        register_in_occupancy_grid(&mut g, er, false);

        // Footprint rows 1..=2, cols 2..=3, value 16384 in bits 14-15 — except the
        // pre-blocked (1,3) cell which keeps 0x8000.
        for (r, c) in [(1, 2), (2, 2), (2, 3)] {
            assert_eq!(occ(&g, r, c) & 49152, 16384, "cell ({r},{c})");
        }
        assert_eq!(occ(&g, 1, 3) & 49152, 32768, "pre-blocked cell preserved");
        // Cells outside the 2×2 footprint are untouched (proves it is not a blanket
        // fill — R3: a wrong bbox scale in i10/i11 would stamp these).
        assert_eq!(occ(&g, 0, 0) & 49152, 0);
        assert_eq!(occ(&g, 3, 3) & 49152, 0);
        assert_eq!(occ(&g, 1, 1) & 49152, 0);
    }

    #[test]
    fn register_in_occupancy_grid_blocker_uses_stronger_value() {
        // A bit-0x1000 blocker stamps 0x8000 (32768) and — unlike the movable path —
        // does NOT honour the `!= 32768` skip. z2 = true would instead stamp 16384.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.world.dim0 = 4;
        g.world.dim1 = 4;
        alloc_occupancy_grid(&mut g);
        // Exit-style def (bit 0x1000 dispatches entity_descriptor to def_w).
        let mut def = vec![0i32; 30];
        def[2] = pack_lo_hi(0, 0);
        def[3] = pack_lo_hi(0, 0); // zero extent -> a single-tile footprint
        g.canvas.def_w = vec![def];
        let mut ent = vec![0i32; 11];
        ent[3] = 4096; // bit 0x1000 blocker (no movable bit -> entity_point projects col 0)
        ent[4] = 0;
        ent[0] = pack_lo_hi(1, 1); // packed tile (1,1) -> fixed-point centre via entity_point
        g.canvas.placement_exits = vec![ent];

        let er = EntityRef {
            src: EntitySource::Exit,
            row: 0,
        };
        register_in_occupancy_grid(&mut g, er, false);
        // entity_point projects tile (1,1) to fixed-point 1<<12 = 4096 in each axis
        // (bit 0x1000 adds the zero col-5 offset, not the half-cell 2048); >> 11 = 2.
        // The zero-extent def gives a single stamped cell (2, 2), value 0x8000.
        assert_eq!(occ(&g, 2, 2) & 49152, 32768);
        // Every other cell stays clear (single-tile footprint).
        assert_eq!(occ(&g, 0, 0) & 49152, 0);
        assert_eq!(occ(&g, 3, 3) & 49152, 0);
    }

    #[test]
    fn rebuild_occupancy_region_guards_a_null_grid() {
        // Faithful `if (S == null) return;` — no grid, no panic, nothing built.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.world.dim0 = 4;
        g.world.dim1 = 4;
        assert!(g.canvas.tile_render.is_empty());
        rebuild_occupancy_region(&mut g, 0, 0, 8, 8, true); // must not panic
        assert!(g.canvas.tile_render.is_empty());
    }

    #[test]
    fn rebuild_occupancy_region_stamps_terrain_walls_and_clears_open_cells() {
        // The terrain half of the pass (no entities): an unwalkable base tile —
        // bit 0x8000 clear OR low byte 0xFF, the same rule as tile_walkable —
        // blocks all four of its half-tile sub-cells with 0x8000; every open cell
        // is CLEARED (stale occupancy erased), and z2 = true resets the resident
        // world-object short to -1.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.world.dim0 = 4;
        g.world.dim1 = 4;
        alloc_occupancy_grid(&mut g);
        alloc_entity_spatial_grid(&mut g); // scan_entities walks it (all -1)
                                           // All tiles walkable (0x8000, low byte 0)…
        g.world.tile_map = vec![vec![0x8000i32; 4]; 4];
        // …except tile (col 2, row 1): bit 0x8000 clear; and tile (col 0, row 3):
        // low byte 0xFF (the second unwalkability rule).
        g.world.tile_map[1][2] = 0;
        g.world.tile_map[3][0] = 0x8000 | 0xFF;
        // Stale state the pass must erase: an open cell pre-stamped 16384 and a
        // resident world-object byte in another cell's high half.
        let stale = occupancy_index(0, 0, g.world.dim0);
        g.canvas.tile_render[stale] = 16384;
        let resident = occupancy_index(5, 5, g.world.dim0);
        g.canvas.tile_render[resident] = 99 << 16;

        rebuild_occupancy_region(&mut g, 0, 0, 8, 8, true);

        for row in 0..8 {
            for col in 0..8 {
                let wall = (row >> 1 == 1 && col >> 1 == 2) || (row >> 1 == 3 && col >> 1 == 0);
                let cell = occ(&g, row, col);
                if wall {
                    assert_eq!(cell & 49152, 32768, "wall sub-cell ({row},{col})");
                } else {
                    // Open cells are fully cleared — including the pre-stamped
                    // stale one (an always-stamp perturbation dies here, R3).
                    assert_eq!(cell & 49152, 0, "open sub-cell ({row},{col})");
                }
                // z2 = true: the resident world-object short is reset to -1 on
                // EVERY cell (including the one that carried 99).
                assert_eq!(
                    ((cell & MASK_HI) >> 16) as i16,
                    -1,
                    "resident short not reset at ({row},{col})"
                );
            }
        }
    }

    #[test]
    fn rebuild_occupancy_region_restamps_resident_entities() {
        // The entity half: over an all-walkable map, a linked 0x20 movable
        // creature is re-registered (its footprint re-stamped 16384 through
        // register_in_occupancy_grid), and z2 = false leaves the resident
        // world-object short alone.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.world.dim0 = 4;
        g.world.dim1 = 4;
        alloc_occupancy_grid(&mut g);
        alloc_entity_spatial_grid(&mut g);
        g.world.tile_map = vec![vec![0x8000i32; 4]; 4];
        // The movable creature of the register test: def bbox (0,0)-(2048,2048),
        // anchored at fixed-point (4096, 2048) ⇒ footprint rows 1..=2, cols 2..=3.
        let mut def = vec![0i32; 30];
        def[2] = pack_lo_hi(0, 0);
        def[3] = pack_lo_hi(2048, 2048);
        g.canvas.npc_defs = vec![def];
        let mut npc = vec![0i32; 32];
        npc[3] = 32 | 8; // 0x20 movable + bit 8 (position from cols 4/5, as a
                         // real built creature row carries); no 0x8000 passable
        npc[11] = 0;
        npc[4] = 4096; // f59a tile (col 1, row 0) (x >> 12 = 1)
        npc[5] = 2048;
        npc[1] = 0xFFFF; // col-1 low = -1 (list end)
        g.canvas.npc_entities = vec![npc];
        g.world.entities = vec![EntityRef {
            src: EntitySource::Npc,
            row: 0,
        }];
        g.world.entity_spatial_grid[0][1] = 0; // linked at tile (col 1, row 0)
                                               // A resident world-object short that z2 = false must NOT touch.
        let resident = occupancy_index(0, 0, g.world.dim0);
        g.canvas.tile_render[resident] = 99 << 16;

        rebuild_occupancy_region(&mut g, 0, 0, 8, 8, false);

        for (r, c) in [(1, 2), (1, 3), (2, 2), (2, 3)] {
            assert_eq!(
                occ(&g, r, c) & 49152,
                16384,
                "footprint cell ({r},{c}) not re-stamped"
            );
        }
        // Outside the footprint stays clear (not a blanket fill).
        assert_eq!(occ(&g, 0, 0) & 49152, 0);
        assert_eq!(occ(&g, 3, 3) & 49152, 0);
        // z2 = false preserved the resident short.
        assert_eq!(
            ((occ(&g, 0, 0) & MASK_HI) >> 16) as i16,
            99,
            "z2 = false must not reset the resident world-object short"
        );
    }

    #[test]
    fn rebuild_occupancy_region_stamps_a_blocker_cell_directly() {
        // A 0x1000 row WITHOUT the passable flag 0x8000 blocks every cell whose
        // bbox its own bbox touches — stamped 0x8000 directly on the processed
        // cell (not through register_in_occupancy_grid). With the passable flag
        // set, it blocks nothing (the flags & 32768 gate).
        let mut g = Game::default();
        class_init_all(&mut g);
        g.world.dim0 = 4;
        g.world.dim1 = 4;
        alloc_occupancy_grid(&mut g);
        alloc_entity_spatial_grid(&mut g);
        g.world.tile_map = vec![vec![0x8000i32; 4]; 4];
        // Exit-style def (0x1000 dispatches entity_descriptor to def_w), zero
        // extent ⇒ the entity bbox is the point (4096, 4096).
        let mut def = vec![0i32; 30];
        def[2] = pack_lo_hi(0, 0);
        def[3] = pack_lo_hi(0, 0);
        g.canvas.def_w = vec![def];
        let mut ent = vec![0i32; 11];
        ent[3] = 4096; // 0x1000 blocker
        ent[0] = pack_lo_hi(1, 1); // packed tile ⇒ entity_point (4096, 4096)
        ent[1] = 0xFFFF; // list end
        g.canvas.placement_exits = vec![ent];
        g.world.entities = vec![EntityRef {
            src: EntitySource::Exit,
            row: 0,
        }];
        g.world.entity_spatial_grid[1][1] = 0;

        rebuild_occupancy_region(&mut g, 0, 0, 8, 8, false);

        // The point (4096, 4096) sits on the shared corner of cells (1,1), (1,2),
        // (2,1), (2,2) — the inclusive bbox_intersect blocks all four.
        for (r, c) in [(1, 1), (1, 2), (2, 1), (2, 2)] {
            assert_eq!(occ(&g, r, c) & 49152, 32768, "blocker cell ({r},{c})");
        }
        assert_eq!(occ(&g, 0, 0) & 49152, 0);
        assert_eq!(occ(&g, 3, 3) & 49152, 0);

        // The passable flag disarms it: re-run with 0x8000 set — every cell clear.
        g.canvas.placement_exits[0][3] = 4096 | 32768;
        rebuild_occupancy_region(&mut g, 0, 0, 8, 8, false);
        for (r, c) in [(1, 1), (1, 2), (2, 1), (2, 2)] {
            assert_eq!(occ(&g, r, c) & 49152, 0, "passable blocker cell ({r},{c})");
        }
    }

    #[test]
    fn reset_level_tables_clears_modeled_world_state() {
        // a.q(): every modeled world-construction table is nulled, the tallies and
        // the region-music/player-map slots reset, and scripted_input_lock cleared.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.player_state = vec![0i32; 55];
        g.world.dim0 = 8;
        g.world.dim1 = 8;
        g.world.tile_map = vec![vec![1i32; 4]; 4];
        g.world.entity_spatial_grid = vec![vec![0i32; 4]; 4];
        g.world.entities = vec![EntityRef {
            src: EntitySource::Player,
            row: 0,
        }];
        g.world.tally_c = 7;
        g.world.tally_e = 9;
        g.world.placement_item_count = 5;
        g.canvas.tile_render = vec![1i32; 10];
        g.canvas.npc_entities = vec![vec![0i32; 32]];
        g.canvas.creature_aux = vec![vec![0i32; 2]];
        g.canvas.placement_category_0 = vec![vec![0i32; 9]];
        g.canvas.placement_category_1 = vec![vec![0i32; 9]];
        g.canvas.placement_category_2 = vec![vec![0i32; 8]];
        g.canvas.placement_objects = vec![vec![0i32; 7]];
        g.canvas.placement_items = vec![vec![0i32; 6]];
        g.canvas.placement_exits = vec![vec![0i32; 11]];
        g.canvas.placement_markers = vec![vec![0i32; 6]];
        g.canvas.placement_blobs = vec![vec![1i8; 3]];
        g.canvas.trigger_table = vec![vec![0i32; 7]];
        g.canvas.table_j = vec![vec![0i32; 15]];
        g.canvas.table_o = vec![vec![0i32; 13]];
        g.canvas.player_state[11] = 4;
        g.canvas.region_music_track = 1;
        g.canvas.scripted_input_lock = true;

        unload_world(&mut g);

        assert_eq!((g.world.dim0, g.world.dim1), (-1, -1));
        assert!(g.world.tile_map.is_empty());
        assert!(g.world.entity_spatial_grid.is_empty());
        assert!(g.world.entities.is_empty());
        assert_eq!((g.world.tally_c, g.world.tally_e), (0, 0));
        assert_eq!(g.world.placement_item_count, 0);
        assert!(g.canvas.tile_render.is_empty());
        assert!(g.canvas.npc_entities.is_empty());
        assert!(g.canvas.creature_aux.is_empty());
        assert!(g.canvas.placement_category_0.is_empty());
        assert!(g.canvas.placement_category_1.is_empty());
        assert!(g.canvas.placement_category_2.is_empty());
        assert!(g.canvas.placement_objects.is_empty());
        assert!(g.canvas.placement_items.is_empty());
        assert!(g.canvas.placement_exits.is_empty());
        assert!(g.canvas.placement_markers.is_empty());
        assert!(g.canvas.placement_blobs.is_empty());
        assert!(g.canvas.trigger_table.is_empty());
        assert!(g.canvas.table_j.is_empty());
        assert!(g.canvas.table_o.is_empty());
        assert_eq!(g.canvas.player_state[11], -1);
        assert_eq!(g.canvas.region_music_track, 3);
        assert!(!g.canvas.scripted_input_lock);
    }

    #[test]
    fn build_vertical_runs_caps_untagged_cells() {
        // c.V over an all-floor grid: every cell ends capped at the max run (bits
        // 28-30 = 7) with the top marker bit cleared -> 0x70000000. R3: a wrong
        // pass-3 mask breaks the exact value.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.world.tile_map = vec![vec![0i32; 1]; 3]; // 3 rows, 1 col
        build_vertical_runs(&mut g);
        for row in &g.world.tile_map {
            assert_eq!(row[0], 0x70000000u32 as i32);
        }
    }

    #[test]
    fn build_table_j_o_v_allocate_and_seed() {
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.npc_entities = vec![vec![0i32; 32]; 3]; // 3 creatures
        build_table_j(&mut g);
        build_table_o(&mut g);
        build_table_v(&mut g);
        // c.n: 1 + npc.len rows of 15, all -1 except col3 = 0x10000 (skip flag).
        assert_eq!(g.canvas.table_j.len(), 4);
        assert!(g.canvas.table_j.iter().all(|r| r.len() == 15));
        assert_eq!(g.canvas.table_j[0][0], -1);
        assert_eq!(g.canvas.table_j[0][3], 65536);
        // c.T: 8 rows of 13, all -1 except col3 = 0.
        assert_eq!(g.canvas.table_o.len(), 8);
        assert_eq!(g.canvas.table_o[0][0], -1);
        assert_eq!(g.canvas.table_o[0][3], 0);
        // c.j: 10 rows of 11, cols 6/0/4/5 = -1, other cols stay 0.
        assert_eq!(g.canvas.table_v.len(), 10);
        assert_eq!(g.canvas.table_v[0][6], -1);
        assert_eq!(g.canvas.table_v[0][0], -1);
        assert_eq!(g.canvas.table_v[0][3], 0);
        assert_eq!(g.canvas.table_v[0][1], 0); // an unseeded col stays 0
                                               // Rebuild only re-seeds (f244v != null): a non-seeded col is preserved.
        g.canvas.table_v[0][1] = 99;
        build_table_v(&mut g);
        assert_eq!(g.canvas.table_v[0][1], 99);
        assert_eq!(g.canvas.table_v[0][6], -1);
    }

    #[test]
    fn build_level_constructs_world_and_completes() {
        // A live build_level runs the terrain builders (c.V + the c.n/c.T/c.j
        // tables), the entity table, and now the finish_build_level tail — including
        // the newly-live sprite/layout builders a.l (build_region_track), c.m
        // (build_particles) and c.v (build_spells) — so it RETURNS, driving progress
        // to 100 and setting the region-music zone from the level origin.
        let mut g = setup_small_world();
        g.world.tile_map = vec![vec![0i32; 4]; 4]; // 4x4 floor grid for c.V
        g.world.rebuild_tiles = false; // c.S stays null -> occupancy early-returns
                                       // The boot state c.r() (compute_conversation_region, wired by G-7) reads:
                                       // the sprite-meta table with non-zero divisor slots, as load_master_data
                                       // guarantees on the real path. Sized for the full 273 sprites x 11 shorts
                                       // so build_region_track's marked pages (and the c.m/c.v layout reads at
                                       // 1518/1607/1672/1705) index in bounds, as the real atlas guarantees.
        g.canvas.sprite_meta = vec![0i16; 273 * 11];
        g.canvas.sprite_meta[1622] = 1;
        g.canvas.sprite_meta[1623] = 1;
        // The def_w door-sprite table build_region_track (a.l) reads for each exit
        // (def_w[placement_exits[i][4]][1]); the def-reader fills it on the real path.
        g.canvas.def_w = vec![vec![0i32; 2]];
        // fonts[2] is the plate-banner font build_particles measures with; the atlas
        // font build populates the slot on the real path.
        g.canvas.fonts = vec![Some(gothic_me::Font::get_default_font()); 3];
        // Boot-state request table (init_sprite_atlas allocates it): the now-real
        // load_flagged_sprites pass (c.a(true,50,75)) walks it during the build.
        g.canvas.sprite_load_flags = vec![0i32; 273];
        // The quickslot layout (c.R, batch 6 — nee the build_projectiles collapse)
        // reads the 126/150 HUD sprite regions and font_metrics[1]; the real path
        // has them from the atlas + the font build.
        g.canvas.sprite_regions = vec![None; 273];
        g.canvas.sprite_regions[126] = Some(vec![0i16; 7]);
        g.canvas.sprite_regions[150] = Some(vec![0i16; 7]);
        if g.canvas.font_metrics.len() < 3 {
            g.canvas.font_metrics = vec![0i32; 3];
        }
        g.world.level_origin = 4 << 16; // zone high word 4 -> region_music_track 5
        build_level(&mut g, 10, 20);
        // The load-bar reached 100 and the tail scalars were set.
        assert_eq!(g.level_load_task.progress_percent, 100);
        assert_eq!(g.canvas.region_music_track, 5); // zone 4 -> 5
        assert_eq!(g.canvas.hud_action_id, -1);
        assert!(!g.canvas.paused);
        // c.V transformed the tile grid (every floor cell capped to the max run).
        assert_eq!(g.world.tile_map[0][0], 0x70000000u32 as i32);
        // The build tables were allocated by c.n/c.T/c.j.
        assert_eq!(g.canvas.table_j.len(), 1 + g.canvas.npc_entities.len());
        assert_eq!(g.canvas.table_o.len(), 8);
        assert_eq!(g.canvas.table_v.len(), 10);
        // build_entity_table composed a.d and registered the creature into f59a.
        assert!(!g.world.entities.is_empty());
        assert_eq!(g.world.entity_spatial_grid[2][1], 1); // creature at tile (1,2)
    }

    #[test]
    fn unload_transient_sprites_keeps_persistent_evicts_rest() {
        // c.G: zero the load-request bitmask, then sprite_meta bit 0x2 at short
        // offset 9 keeps a sprite's frame/region caches; the rest are evicted.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.sprite_meta = vec![0i16; 22]; // two sprites, 11 shorts each
        g.canvas.sprite_meta[9] = 2; // sprite 0 persistent (keep bit set)
        g.canvas.sprite_meta[11 + 9] = 0; // sprite 1 evictable
        g.canvas.sprite_frames = vec![Some(vec![None]), Some(vec![None])];
        g.canvas.sprite_regions = vec![Some(vec![0i16]), Some(vec![0i16])];
        g.canvas.sprite_load_flags = vec![0x5, 0x9]; // pending load requests
        g.canvas.loose_png_bytes = vec![1];
        g.canvas.loose_off_bytes = vec![2];

        unload_transient_sprites(&mut g);
        assert!(g.canvas.sprite_frames[0].is_some()); // persistent kept
        assert!(g.canvas.sprite_regions[0].is_some());
        assert!(g.canvas.sprite_frames[1].is_none()); // evicted
        assert!(g.canvas.sprite_regions[1].is_none());
        assert_eq!(g.canvas.sprite_load_flags, vec![0, 0]); // f178j zeroed first
        assert_eq!(g.canvas.loose_png_bytes.capacity(), 0);
        assert_eq!(g.canvas.loose_off_bytes.capacity(), 0);
    }

    #[test]
    fn read_placement_triggers_frames_each_opcode_width() {
        // The opcode switch (R10 closed) selects each row's operand width; the
        // trailing col-6 byte only lands correctly if every width is right.
        let mut g = Game::default();
        class_init_all(&mut g);
        let mut body: Vec<i8> = Vec::new();
        body.push(4); // count = 4 triggers
                      // row 0: opcode 8 -> four operand bytes (cols 2..=5), then trailing byte.
        body.extend_from_slice(&[8, 10, 11, 12, 13, 60]);
        // row 1: opcode 4 -> one i16 operand (col 2), then trailing byte.
        body.push(4);
        push_u16(&mut body, 0x1234);
        body.push(61);
        // row 2: opcode 12 -> byte, i16, byte (cols 2,3,4), then trailing byte.
        body.push(12);
        body.push(7);
        push_u16(&mut body, 0x00AA);
        body.push(9);
        body.push(62);
        // row 3: opcode 99 (default) -> NO operands, then trailing byte.
        body.extend_from_slice(&[99, 63]);

        let mut dis = ByteSource::new(body);
        read_placement_triggers(&mut g, &mut dis).unwrap();
        let t = &g.canvas.trigger_table;
        assert_eq!(t.len(), 4);
        assert!(t.iter().all(|r| r[1] == 1)); // col 1 stamped 1 on every row
        assert_eq!(t[0][0], 8);
        assert_eq!(&t[0][2..6], &[10, 11, 12, 13][..]);
        assert_eq!(t[0][6], 60);
        assert_eq!(t[1][0], 4);
        assert_eq!(t[1][2], 0x1234); // i16 sign-extended into the int cell
        assert_eq!(t[1][6], 61);
        assert_eq!(t[2][0], 12);
        assert_eq!((t[2][2], t[2][3], t[2][4]), (7, 0x00AA, 9));
        assert_eq!(t[2][6], 62);
        // The default opcode reads no operands — the trailing byte still frames.
        assert_eq!(t[3][0], 99);
        assert_eq!(t[3][2], 0); // untouched by the default arm
        assert_eq!(t[3][6], 63);
    }

    #[test]
    fn read_placement_creatures_decodes_a_row_and_bumps_tallies() {
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.player_state = vec![0i32; 55];
        g.canvas.player_state[11] = 0; // current map id (indexes enemies_killed_mask)
        g.canvas.enemies_killed_mask = vec![0]; // no spawn killed
        g.canvas.npc_defs = vec![vec![0i32; 30]]; // one def row (index 0)
        g.canvas.npc_defs[0][27] = 5; // class byte i4
        g.canvas.npc_defs[0][6] = 0x1234; // packed size -> col 12
        g.canvas.npc_defs[0][23] = -1;
        g.canvas.npc_defs[0][24] = -1;
        g.canvas.npc_defs[0][26] = -1;
        g.canvas.npc_defs[0][21] = -1;
        g.canvas.npc_defs[0][13] = 0; // no 0x800 -> creature_init returns 0

        // count=1, then: def, b2, b3, col14, col15, b4, op0(default), op1(case2)+hi, col27.
        let body: Vec<i8> = vec![1, 0, 3, 2, -1, -1, 5, 4, 2, 7, 9];
        let mut dis = ByteSource::new(body);
        read_placement_creatures(&mut g, &mut dis).unwrap();

        let q = &g.canvas.npc_entities;
        assert_eq!(q.len(), 1);
        assert_eq!(q[0][11], 0);
        assert_eq!(q[0][4], 3 * 4096 + 2048); // 14336
        assert_eq!(q[0][5], 2 * 4096 + 4095); // 12287
        assert_eq!(q[0][12], 0x1234_1234); // pack_lo_hi(size, size)
        assert_eq!(q[0][13], 1024 | 4096); // b4 = 0b101 -> bits 0 and 2
        assert_eq!((q[0][14], q[0][15]), (-1, -1));
        assert_eq!(q[0][17], -1); // op0 default arm
        assert_eq!(q[0][18], 0x0007_0002); // op1 case 2: pack_lo_hi(2, 7)
        assert_eq!(q[0][19], 0); // creature_init: def lacks 0x800
        assert_eq!(q[0][21], -1);
        // The trailing class byte only lands in col 27 if every conditional read
        // (op0 reads no hi byte, op1 does) framed correctly — the in-test control.
        assert_eq!(q[0][27], 9);
        assert_eq!(g.world.tally_c, 1); // non-boss class -> f57c += 1
        assert_eq!(g.world.tally_j, 1); // only the op1 case-2 bump
        assert_eq!(
            (g.world.tally_b, g.world.tally_l, g.world.tally_k),
            (0, 0, 0)
        );
        assert!(g.world.rebuild_tiles); // class 5 is not in {6..=8, 9} -> set true
    }

    #[test]
    fn creature_init_gates_on_flag_and_bumps_tally_j() {
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.npc_entities = vec![vec![0i32; 32]];
        g.canvas.npc_defs = vec![vec![0i32; 30]];

        // Flag 0x800 absent: returns 0, does NOT bump tally_j (the R3-style control).
        g.canvas.npc_defs[0][13] = 0;
        let before = g.world.tally_j;
        assert_eq!(creature_init(&mut g, 0), 0);
        assert_eq!(g.world.tally_j, before);

        // Flag present, magnitude 0 -> i6 = 0: the three random_below(1) draws are 0,
        // so the result is the base 2 plus three random_below(2) draws in {0,1};
        // tally_j is bumped once.
        g.canvas.npc_defs[0][13] = 0x800;
        g.canvas.npc_defs[0][12] = 0;
        let v = creature_init(&mut g, 0);
        assert!(
            (2..=5).contains(&v),
            "creature_init base+jitter out of range: {v}"
        );
        assert_eq!(g.world.tally_j, before + 1);
    }

    #[test]
    fn read_placement_objects_packs_rows_reserves_tail_and_flags_from_bitmask() {
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.player_state = vec![0i32; 55];
        g.canvas.player_state[11] = 0; // current map id
        g.canvas.level_bitmask_o = vec![0b0010]; // bit 1 set -> object 1 consumed
        g.world.tally_j = 3; // reserved-tail sizing

        let mut body: Vec<i8> = Vec::new();
        body.push(2); // count = 2 objects
        body.extend_from_slice(&[5, 1, 2, 3, 4, 9]); // obj0: id, pos0(lo,hi), pos5(lo,hi), type
        body.extend_from_slice(&[6, -1, 0, 0, 0, 1]); // obj1
        let mut dis = ByteSource::new(body);
        read_placement_objects(&mut g, &mut dis).unwrap();

        let o = &g.canvas.placement_objects;
        assert_eq!(o.len(), 2 + 3 + 15); // count + tally_j + 15
        assert_eq!(o[0][4], 5);
        assert_eq!(o[0][0], 0x0002_0001); // pack_lo_hi(1, 2)
        assert_eq!(o[0][5], 0x0004_0003);
        assert_eq!(o[0][6], 9);
        assert_eq!(o[0][3], 0); // bitmask bit 0 clear
        assert_eq!(o[1][4], 6);
        assert_eq!(o[1][0], 0x0000_FFFF); // pack_lo_hi(-1, 0): low byte sign-extended
        assert_eq!(o[1][3], 0x10000); // bitmask bit 1 set -> flagged
                                      // A reserved-tail row was cleared to -1 in cols 0 and 4 (never written).
        assert_eq!(o[19][0], -1);
        assert_eq!(o[19][4], -1);
    }

    #[test]
    fn read_placement_items_and_markers_pack_and_count() {
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.player_state = vec![0i32; 55];
        g.canvas.player_state[11] = -1; // map unset -> no bitmask indexing
        g.world.tally_n = 2;

        let mut body: Vec<i8> = Vec::new();
        body.push(1); // 1 item
        body.extend_from_slice(&[7, 10, 20, 30, 40]); // id, pos0(lo,hi), pos5(lo,hi)
        let mut dis = ByteSource::new(body);
        read_placement_items(&mut g, &mut dis).unwrap();
        assert_eq!(g.world.placement_item_count, 1); // a.j = b2
        let it = &g.canvas.placement_items;
        assert_eq!(it.len(), 1 + 2); // count + tally_n
        assert_eq!(it[0][4], 7);
        assert_eq!(it[0][0], 0x0014_000A); // pack_lo_hi(10, 20)
        assert_eq!(it[0][5], 0x0028_001E);
        assert_eq!(it[2][0], -1); // reserved row cleared

        // Markers: sized exactly count, with a bitmask-driven flag.
        g.canvas.player_state[11] = 0;
        g.canvas.level_bitmask_p = vec![0b01]; // bit 0 -> marker 0 flagged
        let mut mbody: Vec<i8> = Vec::new();
        mbody.push(2);
        mbody.extend_from_slice(&[1, 2, 3, 4, 5]); // marker0
        mbody.extend_from_slice(&[2, 6, 7, 8, 9]); // marker1
        let mut mdis = ByteSource::new(mbody);
        read_placement_markers(&mut g, &mut mdis).unwrap();
        let mk = &g.canvas.placement_markers;
        assert_eq!(mk.len(), 2);
        assert_eq!(mk[0][4], 1);
        assert_eq!(mk[0][0], 0x0003_0002);
        assert_eq!(mk[0][3], 0x10000); // flagged
        assert_eq!(mk[1][3], 0); // not flagged
    }

    #[test]
    fn read_placement_blobs_reads_length_prefixed_bytes() {
        let mut g = Game::default();
        class_init_all(&mut g);
        let mut body: Vec<i8> = Vec::new();
        body.push(3); // count = 3 blobs
        push_u16(&mut body, 3); // blob 0 length
        body.extend_from_slice(&[1, 2, 3]);
        push_u16(&mut body, 0); // blob 1 empty
        push_u16(&mut body, 2); // blob 2 length
        body.extend_from_slice(&[-1, 127]); // signed bytes must survive
        let mut dis = ByteSource::new(body);
        read_placement_blobs(&mut g, &mut dis).unwrap();
        let b = &g.canvas.placement_blobs;
        assert_eq!(b.len(), 3);
        assert_eq!(b[0], vec![1i8, 2, 3]);
        assert_eq!(b[1], Vec::<i8>::new());
        assert_eq!(b[2], vec![-1i8, 127]); // byte[] -> Vec<i8> keeps negatives
    }

    #[test]
    fn read_placement_category_frames_rows_links_def_and_flags() {
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.player_state = vec![0i32; 55];
        g.canvas.player_state[11] = 0; // current map id (indexes the per-level bitmask)
        g.canvas.level_bitmask_t = vec![0b10]; // bit 1 set -> record 1 flagged (0x10000)
        g.world.tally_b = 3; // reserved-tail sizing (category 0 uses tally_b)
        g.canvas.def_e = vec![vec![0i32; 17], vec![0i32; 17]]; // two def_e rows
        g.canvas.def_e[1][10] = 0x55; // linked datum copied into col 8 for id 1

        let mut body: Vec<i8> = Vec::new();
        body.push(2); // count = 2 category-0 records
                      // record 0: id=0, pos0(lo,hi)=(1,2), pos5(lo,hi)=(3,4), generate=0
        body.extend_from_slice(&[0, 1, 2, 3, 4, 0]);
        // record 1: id=1, pos0=(5,6), pos5=(7,8), generate=0
        body.extend_from_slice(&[1, 5, 6, 7, 8, 0]);
        let mut dis = ByteSource::new(body);
        let before = dis.pos;
        read_placement_category(&mut g, &mut dis, 0).unwrap();
        // Fixed 6-byte framing: count byte + 2 records * 6 = 13 bytes.
        assert_eq!(dis.pos - before, 1 + 2 * 6);

        let c = &g.canvas.placement_category_0;
        assert_eq!(c.len(), 2 + 3 + 15); // count + tally_b + 15
        assert_eq!(c[0].len(), 9); // category 0/1 are 9 columns
        assert_eq!(c[0][4], 0);
        assert_eq!(c[0][0], 0x0002_0001); // pack_lo_hi(1, 2)
        assert_eq!(c[0][5], 0x0004_0003);
        assert_eq!(c[0][3], 64); // cat bit 6 set; generate clear; bitmask bit 0 clear
        assert_eq!((c[0][6], c[0][7]), (-1, -1)); // loot slots seeded by the def tail
        assert_eq!(c[0][8], 0); // def_e[0][10] = 0
                                // record 1: linked def datum copied via entity_descriptor (bit 64) + bitmask flag.
        assert_eq!(c[1][4], 1);
        assert_eq!(c[1][8], 0x55); // def_e[1][10]
        assert_eq!(c[1][3], 64 | 0x10000); // cat bit + per-level bitmask bit 1
                                           // A reserved-tail row was cleared to -1 in cols 0 and 4.
        assert_eq!((c[16][0], c[16][4]), (-1, -1));
    }

    #[test]
    fn roll_placement_loot_picks_from_def_g_and_flags_generated() {
        // The generate-flag tail: fills a category row's loot slots from def_g and
        // stamps the generated bit. Candidates for BOTH kinds (col1 0 and 1) so a
        // slot is written whichever way the HG.b(0,100) roll falls (RNG-robust).
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.player_state = vec![0i32; 55];
        g.canvas.player_state[18] = 0; // loot budget floored to 5
        g.canvas.def_g = vec![vec![0i32; 5], vec![0i32; 5]];
        g.canvas.def_g[0][1] = 1; // kind 1 (slot 6)
        g.canvas.def_g[0][4] = 0b1; // pool bit 0
        g.canvas.def_g[0][2] = 2; // magnitude scale (nonzero -> nonzero packed value)
        g.canvas.def_g[1][1] = 0; // kind 0 (slot 7)
        g.canvas.def_g[1][4] = 0b1;
        g.canvas.def_g[1][2] = 2;

        let mut row = vec![0i32; 9];
        row[3] = 64; // links pool 0 (i4 = 0)
        roll_placement_loot(&mut g, &mut row);
        assert_eq!(row[3] & 131072, 131072); // generated flag stamped
        assert!(
            row[6] != 0 || row[7] != 0,
            "roll_placement_loot wrote no loot slot despite a candidate"
        );
    }

    #[test]
    fn read_placement_exits_frames_records_and_derives_coords() {
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.player_state = vec![0i32; 55];
        g.canvas.player_state[11] = -1; // map unset -> the b6==4/5 bitmask branch skips
        g.world.tile_w = 16; // a.i divisor
        g.canvas.def_w = vec![vec![0i32; 6], vec![0i32; 6]];
        g.canvas.def_w[0][2] = 5;
        g.canvas.def_w[0][3] = 5; // equal cols 2/3 -> 0x8000 flag on col 3
        g.canvas.def_w[1][1] = 0; // sprite index base
        g.canvas.def_w[1][2] = 1;
        g.canvas.def_w[1][3] = 2; // unequal -> no 0x8000
        g.canvas.sprite_meta = vec![0i16; 16];
        g.canvas.sprite_meta[5] = 4; // s2 = sprite_meta[def_w[1][1]*11 + 5] = 4 > 1

        let mut body: Vec<i8> = Vec::new();
        body.push(2); // count = 2 exits
                      // record 0 (id 0, b6=8): id, b2, b3, b4, b5, col6, col7, b6, hi8
        body.extend_from_slice(&[0, 1, 1, 0, 0, 0, 7, 8, 0]);
        // record 1 (id 1, b6=0): the sprite-phase branch (s2 > 1)
        body.extend_from_slice(&[1, 2, 2, 0, 0, 0, 7, 0, 0]);
        let mut dis = ByteSource::new(body);
        let before = dis.pos;
        read_placement_exits(&mut g, &mut dis).unwrap();
        // Fixed 9-byte framing: count byte + 2 records * 9 = 19 bytes.
        assert_eq!(dis.pos - before, 1 + 2 * 9);

        let x = &g.canvas.placement_exits;
        assert_eq!(x.len(), 2);
        assert_eq!(x[0].len(), 11);
        assert_eq!(x[0][4], 0);
        assert_eq!(x[0][7], 7);
        // Coord tail (tile_w=16, b4=b5=0): i6 = (1<<12)+0+2048 = 6144 -> >>12 = 1,
        // %4096 = 2048; i7 = (1<<12)-0+4096+0-1 = 8191 -> >>12 = 1, %4096 = 4095.
        assert_eq!(x[0][0], pack_lo_hi(1, 1));
        assert_eq!(x[0][5], pack_lo_hi(2048, 4095));
        assert_eq!(x[0][3] & 0x8000, 0x8000); // def_w[0][2] == [3]
        assert_eq!(x[0][10] & 0x0100_0000, 0x0100_0000); // col10 |= 0x01000000 tail
                                                         // record 1: b6<=0 with s2>1 seeds the phase + m98a bits 0x30000.
        assert_eq!(x[1][4], 1);
        assert_eq!(x[1][10] & 0x30000, 0x30000); // c.m98a set 0x10000 | 0x20000
        assert!((x[1][10] & 0xFFFF) < 4, "phase must be in [0, s2)"); // HG.e(4)
        assert_eq!(x[1][3] & 0x8000, 0); // def_w[1][2] != [3]
        assert_eq!(g.world.tally_c, 1); // b6=8 bumped f57c; b6=0 did not
    }

    #[test]
    fn read_placement_tables_runs_all_ten_in_order_and_consumes_the_body() {
        // Wiring smoke test (D16 retired): all-empty placement (ten zero count
        // bytes) still exercises every sub-parser in sequence — each reads its count
        // byte and sizes its table from the SHARED tallies, a per-parser fingerprint.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.player_state = vec![0i32; 55];
        g.canvas.player_state[11] = -1; // no per-level bitmask indexing (all counts 0)
                                        // Pre-seed the tallies read_map_section would have reset; the object/item/
                                        // category parsers size their reserved tails from them.
        g.world.tally_j = 2;
        g.world.tally_n = 5;
        g.world.tally_b = 1;
        g.world.tally_l = 3;
        g.world.tally_k = 4;

        let body: Vec<i8> = vec![0; 10]; // ten zero count bytes
        let mut dis = ByteSource::new(body);
        read_placement_tables(&mut g, &mut dis).unwrap();

        assert_eq!(dis.pos, 10); // every parser consumed exactly its count byte
        assert_eq!(g.canvas.npc_entities.len(), 0); // creatures (a.f)
        assert_eq!(g.canvas.placement_objects.len(), 2 + 15); // objects: count(0)+tally_j+15
        assert_eq!(g.canvas.placement_items.len(), 5); // items: count(0)+tally_n
        assert_eq!(g.canvas.placement_category_0.len(), 1 + 15); // cat0: count(0)+tally_b+15
        assert_eq!(g.canvas.placement_category_0[0].len(), 9);
        assert_eq!(g.canvas.placement_category_1.len(), 3 + 15); // cat1: count(0)+tally_l+15
        assert_eq!(g.canvas.placement_exits.len(), 0); // exits (a.h)
        assert_eq!(g.canvas.placement_category_2.len(), 4 + 15); // cat2: count(0)+tally_k+15
        assert_eq!(g.canvas.placement_category_2[0].len(), 8);
        assert_eq!(g.canvas.placement_markers.len(), 0); // markers (a.n)
        assert_eq!(g.canvas.trigger_table.len(), 0); // triggers (a.k)
        assert_eq!(g.canvas.placement_blobs.len(), 0); // blobs (a.j)
    }

    // --- movement / player-walk slice (increment 12) ---

    /// Minimal but structurally valid slot-0 player model for movement/combat
    /// fixtures.  The live game always loads this model before `player_move_tick`;
    /// a model-flagged test player must therefore provide the same owner rather
    /// than relying on the old, pre-`update_player_pose` model-less shortcut.
    fn player_tick_model() -> crate::game::Model {
        crate::game::Model {
            // Slot 0's pose map can select frames 0..=3.  Empty part streams are
            // sufficient here: `advance_model_anim` treats them as an immediate
            // end, while pose selection still observes a populated model slot.
            streams: vec![vec![Vec::new(); 17]; 4],
            attach: vec![Vec::new(); 4],
            ..crate::game::Model::default()
        }
    }

    /// An 8×8 all-walkable hermetic world with a single movable player at tile
    /// (2, 2), linked into `f59a`, ready for a movement tick. `player_state` is set
    /// so the pre-move boundary branches are all skipped: a live map (`w[12] = 1`),
    /// mid-cycle frame (`frame_counter = 1`), fresh level-1 char (no level-up),
    /// `w[6] = 0` (`p(w) = 0`, not an interaction). Base speed 3000 ⇒ a 1500 step,
    /// which is ≥ 1024 (the box reaches the neighbour tile, so occupancy is
    /// consulted) but < 2048 (the centre stays in tile 2, so no tile-cross trigger).
    fn setup_walk_world() -> Game {
        let mut g = Game::default();
        class_init_all(&mut g);
        g.world.dim0 = 8;
        g.world.dim1 = 8;
        g.world.tile_w = 16;
        g.world.tile_map = vec![vec![0x8000i32; 8]; 8]; // every tile walkable
        g.world.entity_spatial_grid = vec![vec![-1i32; 8]; 8];
        let mut w = vec![0i32; 55];
        w[3] = 16 | 4 | 8; // sprite | def-linked | movable
        w[11] = 71; // map != 0
        w[12] = 1; // (short) w[12] > 0
        w[42] = -1; // no equipped weapon (the new-game default)
        w[45] = -1; // no equipped spell (the auto-target arm reads both, batch 7)
        w[17] = 0; // current XP
        w[18] = 1; // level 1 -> threshold 60 > XP, so no level-up
        w[16] = 3000; // base speed
        w[52] = 1500; // this-tick step (1024 ..< 2048)
        w[4] = 2 * 4096 + 2048; // centre x of tile (2, 2)
        w[5] = 2 * 4096 + 2048; // centre y
        w[0] = pack_lo_hi(2, 2);
        w[2] = pack_lo_hi(0, 0); // running index 0
        w[1] = -1;
        g.canvas.player_state = w;
        g.canvas.models = vec![None; 8];
        g.canvas.models[0] = Some(player_tick_model());
        g.canvas.frame_counter = 1;
        g.canvas.game_state = 6;
        g.shell.hud_overlay_active = false;
        g.world.entities = vec![PLAYER];
        link_entity(&mut g, PLAYER);
        g
    }

    /// Run one player-movement tick. Since increment 23 the tick RUNS TO COMPLETION
    /// on a plain walk (the movement slice + the ported walk-anim tail); the pre-move
    /// branches and the fire/attack path stay off for the walk state the tests set,
    /// so the call must not panic.
    fn run_move_tick(g: &mut Game) {
        player_move_tick(g, &gothic_jvm::VirtualClock::new(0));
    }

    #[test]
    fn player_death_latches_once_and_offers_the_continue_box() {
        // Batch 6: at 0 HP the tick takes the DEATH branch — the pose-16 set, the
        // ONCE-latched sweep (0x800000: the death trigger, sound 30, the hide bit,
        // the target/probe resets, the modal closes), the intent clears, the early
        // return. A second tick must NOT re-run the sweep (the latch holds).
        let mut g = setup_walk_world();
        g.canvas.trigger_table = vec![vec![0i32; 7]]; // the c.t guard
                                                      // The continue box renders through fonts[2]/font_metrics (the boot supplies
                                                      // them on the real path); the localized bodies resolve to "" off-table.
        g.canvas.fonts = vec![Some(gothic_me::Font::get_default_font()); 3];
        g.canvas.font_metrics = vec![0i32; 3];
        g.canvas.sprite_meta = vec![0i16; 1624];
        g.canvas.player_state[12] = 0; // dead (low HP short 0)
        g.shell.context_register[3] = 1; // vibration enabled
        g.canvas.combat_target = 3;
        g.canvas.quickslot_use_open = true;
        g.canvas.move_intent_right = true;
        run_move_tick(&mut g);
        assert_ne!(
            g.canvas.player_state[3] & 0x800000,
            0,
            "the death sweep did not latch"
        );
        assert_ne!(
            g.canvas.player_state[3] & 0x8000,
            0,
            "the hide bit did not set"
        );
        assert_eq!(g.canvas.combat_target, -1, "the target did not clear");
        assert!(
            !g.canvas.quickslot_use_open,
            "the quickslot USE overlay did not close (G-26: the real c.h flag)"
        );
        assert!(!g.canvas.move_intent_right, "the intents did not clear");
        assert_eq!(
            g.shell.device_control.ops(),
            &[gothic_me::HostDeviceOp::StartVibra {
                freq: 50,
                duration_ms: 1000,
            }]
        );
        let pos = g.canvas.player_state[4];
        run_move_tick(&mut g); // the latch holds; still no movement
        assert_eq!(g.canvas.player_state[4], pos, "a dead player must not move");
        assert_eq!(
            g.shell.device_control.ops().len(),
            1,
            "the one-time death latch must also suppress a second buzz"
        );
        // The death anim is complete on the model-less test player, so FIRE offers
        // the continue box — no saves exist, so the New-Game arm (1) is wired.
        g.canvas.move_intent_walk = true;
        run_move_tick(&mut g);
        assert!(g.canvas.in_message_box, "the continue box did not open");
        assert_eq!(
            g.canvas.soft_key_left_action, 1,
            "no saves: the box must wire the New-Game arm"
        );
    }

    #[test]
    fn player_level_up_grants_the_stats_once_the_threshold_is_met() {
        // Batch 6: XP (w[17]) at the level-0 threshold bumps w[18], grants +10 LP
        // (stat 24) and +10 to the HP pair (stat 2), plus the live particle burst.
        let mut g = setup_walk_world();
        crate::world::build_table_o(&mut g); // the effect arena (the burst writes it)
                                             // The harness player is level 1 (threshold 60); grant exactly enough XP.
        let need = level_xp_threshold(g.canvas.player_state[18]);
        assert!(need >= 0, "level 1 has a threshold");
        g.canvas.player_state[17] = need;
        let lp0 = g.canvas.player_state[19]; // stat 24 -> w[19] (LP)
        run_move_tick(&mut g);
        assert_eq!(g.canvas.player_state[18], 2, "the level did not bump");
        assert_eq!(
            g.canvas.player_state[19],
            lp0 + 10,
            "the +10 LP grant did not land"
        );
    }

    #[test]
    fn player_walks_right_over_a_walkable_tile() {
        // Feed the RIGHT movement intent; the player advances one step (1500 fixed-
        // point units) into the walkable neighbour, staying in tile 2 (no trigger).
        let mut g = setup_walk_world();
        let x0 = g.canvas.player_state[4];
        g.canvas.move_intent_right = true;
        run_move_tick(&mut g);
        assert_eq!(
            g.canvas.player_state[4],
            x0 + 1500,
            "the player advanced right by the step"
        );
        assert_eq!(
            g.canvas.player_state[0],
            pack_lo_hi(2, 2),
            "still tile (2,2)"
        );
        assert_eq!(g.canvas.player_state[30], 1, "facing right");
    }

    #[test]
    fn player_walks_down_over_a_walkable_tile() {
        let mut g = setup_walk_world();
        let y0 = g.canvas.player_state[5];
        g.canvas.move_intent_down = true;
        run_move_tick(&mut g);
        assert_eq!(
            g.canvas.player_state[5],
            y0 + 1500,
            "advanced down by the step"
        );
        assert_eq!(g.canvas.player_state[30], 2, "facing down");
    }

    #[test]
    fn player_blocked_by_a_wall_does_not_move() {
        // Wall the entire right column (tile x = 3): the RIGHT step's destination box
        // reaches a blocked tile, and both perpendicular neighbours are walls too, so
        // no wall-slide is possible. The player must NOT move. R3: with the wall
        // removed (setup_walk_world alone) the same tick DOES move (the test above).
        let mut g = setup_walk_world();
        for row in g.world.tile_map.iter_mut() {
            row[3] = 0; // clear bit 0x8000 -> tile (3, y) not walkable
        }
        let x0 = g.canvas.player_state[4];
        g.canvas.move_intent_right = true;
        run_move_tick(&mut g);
        assert_eq!(
            g.canvas.player_state[4], x0,
            "a blocked direction leaves the player put"
        );
        assert_eq!(
            g.canvas.player_state[0],
            pack_lo_hi(2, 2),
            "still tile (2,2)"
        );
    }

    #[test]
    fn full_input_path_right_key_walks_the_player() {
        // The headline path (hermetic): a device RIGHT key (-4 -> button 2 -> action
        // 30) fed through the increment-7 edge machine, then process_input_actions
        // (Y) sets move_intent_right, then the movement tick (Z) advances the player.
        let mut g = setup_walk_world();
        let x0 = g.canvas.player_state[4];
        let clock = gothic_jvm::VirtualClock::new(0);
        crate::input::key_pressed(&mut g, -4); // RIGHT: records button 2
        crate::input::process_key_edges(&mut g); // arm action 30
        crate::input::process_input_actions(&mut g, &clock); // Y: world case-6 sets intent
        assert!(
            g.canvas.move_intent_right,
            "the key set the movement intent"
        );
        run_move_tick(&mut g); // Z: consume the intent, move
        assert_eq!(
            g.canvas.player_state[4],
            x0 + 1500,
            "the key walked the player"
        );
    }

    /// A one-slot model whose walk part (`4 + facing`) carries a two-entry stream —
    /// enough for [`crate::model::advance_model_anim`] to step the pose index. `part`
    /// is the part id the walk selects. The first entry's duration is 0 so the pose
    /// index flips to the second entry in a single in-tile tick (keeps the walk test
    /// off the tile-cross trigger boundary).
    fn walk_anim_model(part: usize) -> crate::game::Model {
        let mut parts: Vec<Vec<i8>> = vec![Vec::new(); 17];
        // two 5-byte entries; entry 0 duration 0 (flips at tick 1), entry 1 duration 5.
        parts[part] = vec![0, 0, -1, -1, -1, 5, 1, -1, -1, -1];
        crate::game::Model {
            streams: vec![parts],
            attach: Vec::new(),
            meta: Vec::new(),
            blobs: Vec::new(),
            matrices: Vec::new(),
            tail: Vec::new(),
            regions: Vec::new(),
            images: Vec::new(),
            anchors: Vec::new(),
        }
    }

    /// THE PLAYER WALK-ANIM (hermetic): walking the player through `player_move_tick`
    /// drives its own model animation. The tick selects the walk part (`4 + facing`)
    /// via `set_anim` and steps the animation stream (`advance_model_anim`), so the
    /// pose index `iU` (`col7` low) — the value the renderer reads — advances across
    /// ticks. R3: clearing the model flag (`col3 & 4`) makes `set_anim`/advance no-ops
    /// and the pose never changes, proving the animation is caused by the walk wiring.
    #[test]
    fn player_model_animates_across_a_walk() {
        // Walk UP one in-tile step (facing 0 ⇒ walk part 4); return the pose index
        // `iU` (col7 low) the model reached.
        fn max_iu_over_a_walk(model_flag: bool) -> i32 {
            let mut g = setup_walk_world();
            if !model_flag {
                g.canvas.player_state[3] &= !4; // R3 perturbation: strip the MODEL flag
            }
            // Bind model slot 0 (col7 high = 0) and load a model whose UP-walk part
            // (part 4) carries a two-entry stream.
            g.canvas.models = vec![Some(walk_anim_model(4))];
            g.canvas.player_state[6] = 0; // iP = 0 (idle), g = 0
            g.canvas.player_state[7] = 0; // iU = 0, iQ = 0 (slot 0)
            g.canvas.player_state[8] = 0; // iE = 0, iS = 0
            assert_eq!(g.canvas.player_state[7] & 0xFFFF, 0, "starts at iU = 0");
            // A single UP step stays inside tile (2, 2) (1500 < the 2048 half-tile),
            // so the tick runs to completion; the walk part's stream flips iU to 1.
            g.canvas.move_intent_up = true;
            player_move_tick(&mut g, &gothic_jvm::VirtualClock::new(0));
            assert_eq!(
                g.canvas.player_state[0],
                pack_lo_hi(2, 2),
                "the anim walk stays in tile (2,2) — no tile-cross trigger"
            );
            g.canvas.player_state[7] & 0xFFFF
        }

        // The walking player animates: the pose index reaches the second stream entry.
        assert_eq!(
            max_iu_over_a_walk(true),
            1,
            "the walking player's model must advance its pose index (col7 low)"
        );
        // R3: with the model flag cleared set_anim/advance are no-ops — no animation.
        assert_eq!(
            max_iu_over_a_walk(false),
            0,
            "an off-model player must not animate (R3 perturbation)"
        );
    }

    /// A player at tile (5, 5) with an adjacent low-HP target creature (npc 0), the
    /// combat target pre-acquired (`combat_target`/`has_combat_target`) — the auto-target
    /// arm is a boundary, so the test injects the acquisition the fire path consumes. The
    /// player is unarmed (`w[42] = -1`), has no spell (`w[45] = -1`), and on a live map
    /// (`w[11] = 1`, so the fire flag survives the top-of-`Z` clear). `w[15]` is large so
    /// the hit always lands and the player cooldown floors at 10; `w[14] = 6` gives the
    /// same [8, 10] curve as the inc-17 NPC headline.
    fn game_player_attacks_target() -> Game {
        let mut g = Game::default();
        class_init_all(&mut g);
        g.shell.rng = crate::jrandom::JavaRandom::with_seed(0x1234_5678);

        let mut def = vec![0i32; 30];
        def[14] = 0; // target armour (type 5) — bare
        def[27] = 0; // non-hostile ⇒ counted toward active_enemy_count
        g.canvas.npc_defs = vec![def];

        // The player (a.d[0]) — model entity, unarmed, alive, on map 1.
        let mut w = vec![0i32; 56];
        w[2] = 0;
        w[3] = 0x10 | 4; // player | MODEL (so p(w) returns the anim part)
        w[4] = 5 * 4096 + 2048;
        w[5] = 5 * 4096 + 2048;
        w[0] = pack_lo_hi(5, 5);
        w[1] = -1;
        w[11] = 1; // live map ⇒ fire not cleared; kill-bit → enemies_killed_mask[1]
        w[12] = (100 & 0xFFFF) | (100 << 16);
        w[14] = 6; // stat_f ⇒ damage curve
        w[15] = 4701; // stat_m ⇒ always-hit + the min (10) player cooldown
        w[16] = 3000; // base speed
        w[18] = 1; // level 1 (threshold 60 > 0 XP ⇒ no level-up)
        w[42] = -1; // unarmed (c.a() weapon == null)
        w[45] = -1; // no equipped spell
        g.canvas.player_state = w;
        g.canvas.models = vec![None; 8];
        g.canvas.models[0] = Some(player_tick_model());

        // The target creature (npc 0 = a.d[1]) at the same tile, ~700 units east
        // (well inside the player's 1024 unarmed reach), 20 HP.
        let mut tgt = vec![0i32; 32];
        tgt[2] = 1;
        tgt[3] = 0x20; // creature ⇒ can be damaged + counted
        tgt[4] = 5 * 4096 + 2048 + 700;
        tgt[5] = 5 * 4096 + 2048;
        tgt[0] = pack_lo_hi(5, 5);
        tgt[11] = 0; // def index
        tgt[12] = (20 & 0xFFFF) | (20 << 16);
        tgt[14] = -1;
        tgt[15] = -1;
        tgt[16] = -1;
        tgt[20] = -1;
        tgt[21] = -1;
        tgt[22] = -1;
        g.canvas.npc_entities = vec![tgt];
        g.canvas.active_enemy_count = 1;
        g.canvas.enemies_killed_mask = vec![0i32; 2];
        // The container_contents table a real level builds — a free slot so the target's
        // death loot spawn (`spawn_death_loot`, G-161) can reserve its corpse slot.
        g.canvas.container_contents = vec![0i32; 4];
        g.world.tally_c = 0;

        // The device viewport — the LIVE auto-target arm (batch 7) validates the
        // target ON SCREEN (camera-relative within the viewport).
        g.canvas.screen_width = 240;
        g.canvas.screen_height = 320;
        // The preset target; the live arm re-validates and re-acquires it each tick.
        g.canvas.combat_target = 0;
        g.canvas.has_combat_target = true;
        g.canvas.melee_lock_target = -1;
        g.canvas.melee_in_progress = false;
        g.canvas.attack_cooldown = -1; // < 0 ⇒ the first fire arms immediately

        g.world.dim0 = 20;
        g.world.dim1 = 20;
        g.world.tile_map = vec![vec![0x8000i32; 20]; 20];
        g.world.entity_spatial_grid = vec![vec![-1i32; 20]; 20];
        g.world.entities = vec![
            PLAYER,
            EntityRef {
                src: EntitySource::Npc,
                row: 0,
            },
        ];
        g.canvas.tile_render = vec![0i32; (20 * 2) * (20 * 2) * 3];
        g.canvas.game_state = 6;
        g.canvas.frame_counter = 1; // off the % 20 HP-regen tick

        g
    }

    /// THE ARMED MELEE (batch 7): an equipped enchanted sword swings through the
    /// live weapon profile — the def_e columns drive the damage and the affix-8
    /// enchant spawns the kind-4 flash at the target on the hit.
    #[test]
    fn armed_melee_uses_the_weapon_profile_and_spawns_the_enchant_flash() {
        let mut g = game_player_attacks_target();
        crate::world::build_table_o(&mut g); // the effect arena
                                             // A def_e weapon: class 0 melee, reach 1024, damage cols, speed 100.
        let mut we = vec![0i32; 17];
        we[11] = 6; // n (the damage variance)
        we[12] = 100; // v (the cooldown base)
        we[13] = 1024; // k (the reach)
        we[14] = 4; // o (the damage bonus)
        we[15] = 0; // l (the melee class)
        g.canvas.def_e = vec![we];
        // The affix table: def_g[1] col-3 = stat 8 (the flash enchant id).
        g.canvas.def_g = vec![vec![0i32; 4], vec![0, 0, 0, 8]];
        // The equipped weapon row in inventory[0][0]: def 0, affix slot 6 packed
        // (magnitude 2 low | def_g row 1 high).
        let saved_w = g.canvas.player_state.clone();
        crate::canvas::alloc_core_arrays(&mut g); // the inventory owner (resets w — restored)
        g.canvas.player_state = saved_w;
        g.canvas.inventory[0][0][3] = 0x40; // the Cat0 kind flag (the descriptor resolve)
        g.canvas.inventory[0][0][4] = 0;
        g.canvas.inventory[0][0][6] = (2 & 0xFFFF) | (1 << 16);
        g.canvas.inventory[0][0][7] = -1;
        g.canvas.player_state[42] = 0; // equipped

        let hp0 = (g.canvas.npc_entities[0][12] & 0xFFFF) as i16 as i32;
        let mut hp_mid = hp0;
        for _ in 0..30 {
            g.canvas.move_intent_walk = true;
            player_move_tick(&mut g, &gothic_jvm::VirtualClock::new(0));
            hp_mid = (g.canvas.npc_entities[0][12] & 0xFFFF) as i16 as i32;
            if hp_mid < hp0 {
                break;
            }
        }
        assert!(hp_mid < hp0, "the armed swing landed: {hp0} -> {hp_mid}");
        assert!(
            g.canvas
                .table_o
                .iter()
                .any(|r| r[11] == 4 && (r[3] & 0x10000) == 0),
            "the affix-8 enchant hit spawned the kind-4 flash"
        );
    }

    /// THE RANGED EXCHANGE END-TO-END (batch 8 — the projectile sim): an equipped
    /// class-3 BOW fires through the live weapon profile; the launch arms the
    /// player's `table_j` row (spending one arrow from the `w[53]` HIGH pool), the
    /// flight homes tick by tick through `update_projectiles`, and the impact
    /// lands the damage on the creature, which aggro-backs at its shooter.
    #[test]
    fn ranged_bow_shot_flies_through_table_j_and_lands_on_the_creature() {
        let mut g = game_player_attacks_target();
        // The msqrt magnitude LUT (`c.B`) — the flight math needs it.
        g.canvas.magnitude_lut = (0..256)
            .map(|j| ((j as f64).sqrt() * 16.0).round() as i32)
            .collect();
        // The target TWO tiles east (inside the bow range, outside melee).
        g.canvas.npc_entities[0][4] = 7 * 4096 + 2048;
        g.canvas.npc_entities[0][0] = pack_lo_hi(7, 5);
        // A def_e BOW: range 8192, class 3; modest damage columns.
        let mut we = vec![0i32; 17];
        we[11] = 6; // n (the damage variance)
        we[12] = 100; // v (the cooldown base)
        we[13] = 8192; // k (the range — the launch speed divisor)
        we[14] = 4; // o (the damage bonus)
        we[15] = 3; // l (the BOW class)
        g.canvas.def_e = vec![we];
        g.canvas.def_g = vec![vec![0i32; 4]];
        let saved_w = g.canvas.player_state.clone();
        crate::canvas::alloc_core_arrays(&mut g); // the inventory owner (resets w — restored)
        g.canvas.player_state = saved_w;
        g.canvas.inventory[0][0][3] = 0x40; // the Cat0 kind flag (the descriptor resolve)
        g.canvas.inventory[0][0][4] = 0;
        g.canvas.inventory[0][0][6] = -1;
        g.canvas.inventory[0][0][7] = -1;
        g.canvas.player_state[42] = 0; // the bow equipped
        g.canvas.player_state[53] = 5 | (7 << 16); // ammo: 5 bolts | 7 ARROWS
        crate::world::build_table_j(&mut g); // c.n() — the projectile rows (player + 1 npc)
                                             // Re-run the entity table so the table_j rows join a.d with their col-2 indices.
        build_entity_table(&mut g);

        let hp0 = (g.canvas.npc_entities[0][12] & 0xFFFF) as i16 as i32;
        let clock = gothic_jvm::VirtualClock::new(0);
        // Fire until the swing completes into the LAUNCH (the row goes live).
        let mut launched = false;
        for _ in 0..30 {
            g.canvas.move_intent_walk = true;
            player_move_tick(&mut g, &clock);
            if g.canvas.table_j[0][3] & 0x10000 == 0 {
                launched = true;
                break;
            }
        }
        assert!(launched, "the bow swing completed into a live table_j row");
        assert_eq!(
            (g.canvas.player_state[53] >> 16) as i16 as i32,
            6,
            "one ARROW left the w[53] HIGH pool"
        );
        assert_eq!(
            (g.canvas.player_state[53] & 0xFFFF) as i16 as i32,
            5,
            "the bolt pool is untouched"
        );
        // The flight: tick the projectile sim until the row resolves.
        let mut flew = 0;
        for _ in 0..64 {
            if g.canvas.table_j[0][3] & 0x10000 != 0 {
                break;
            }
            crate::canvas::update_projectiles(&mut g, &clock);
            flew += 1;
        }
        assert!(
            g.canvas.table_j[0][3] & 0x10000 != 0,
            "the flight resolved within {flew} ticks"
        );
        assert!(
            flew >= 2,
            "a two-tile shot takes a real multi-tick flight (flew {flew})"
        );
        let hp1 = (g.canvas.npc_entities[0][12] & 0xFFFF) as i16 as i32;
        assert!(hp1 < hp0, "the arrow landed: {hp0} -> {hp1}");
        assert_eq!(
            (g.canvas.npc_entities[0][20] & 0xFFFF) as i16 as i32,
            0,
            "the hit creature aggro-backs at the shooter (a.d[0], the player)"
        );
    }

    /// THE AUTO-TARGET ARM (batch 7, the D41 retirement): with NO preset target,
    /// holding fire self-acquires the nearest valid on-screen creature, and the
    /// action-key cycle wrapping past the table end SUPPRESSES auto-targeting.
    #[test]
    fn auto_target_self_acquires_and_the_cycle_wrap_suppresses() {
        let mut g = game_player_attacks_target();
        g.canvas.combat_target = -1; // no preset: the live arm must acquire
        g.canvas.has_combat_target = false;
        g.canvas.move_intent_walk = true; // fire held
        player_move_tick(&mut g, &gothic_jvm::VirtualClock::new(0));
        assert_eq!(
            g.canvas.combat_target, 0,
            "the arm did not self-acquire the nearest creature"
        );
        assert!(
            g.canvas.has_combat_target,
            "the acquired target is attackable"
        );
        assert!(
            g.canvas.target_plate_text.is_some(),
            "the acquire refreshed the target plate"
        );

        // The action-key cycle: one valid creature -> the probe past it wraps and
        // SUPPRESSES; the suppressed idle player stays untargeted.
        g.canvas.move_intent_walk = false;
        g.canvas.move_intent_action = true; // the cycle key
        player_move_tick(&mut g, &gothic_jvm::VirtualClock::new(0));
        assert_eq!(g.canvas.combat_target, -1, "the wrap left no target");
        assert!(
            g.canvas.auto_target_suppressed,
            "the cycle wrap must suppress auto-targeting"
        );
        g.canvas.move_intent_action = false;
        player_move_tick(&mut g, &gothic_jvm::VirtualClock::new(0));
        assert_eq!(
            g.canvas.combat_target, -1,
            "a suppressed idle player must not re-acquire"
        );
        // Fire lifts the suppression through the acquire path.
        g.canvas.move_intent_walk = true;
        player_move_tick(&mut g, &gothic_jvm::VirtualClock::new(0));
        assert_eq!(
            g.canvas.combat_target, 0,
            "fire re-acquires past the suppression"
        );
        assert!(!g.canvas.auto_target_suppressed);
    }

    /// THE INCREMENT-23 HEADLINE (hermetic): the PLAYER attacks an NPC and it can die.
    /// Holding fire (`move_intent_walk`, input action 35) through `player_move_tick`
    /// arms a melee swing on the pre-acquired target (attack anim part `8 + facing`),
    /// and on the swing's contact tick the ported damage method lowers the target's
    /// `col12` HP; driven lethal, the next `update_npcs` despawns it (marks it dead,
    /// decrements `active_enemy_count`, sets the persistent kill-bit). R3: the same run
    /// with fire never pressed leaves the target at full HP and alive.
    #[test]
    fn player_attacks_an_npc_and_it_dies() {
        // Fire held: the target takes damage and, driven lethal, despawns.
        let mut g = game_player_attacks_target();
        let hp0 = (g.canvas.npc_entities[0][12] & 0xFFFF) as i16 as i32;
        assert_eq!(hp0, 20, "the target starts at 20 HP");

        // A bounded number of fire ticks lands at least one hit (HP strictly drops).
        let mut hp_mid = hp0;
        for _ in 0..30 {
            g.canvas.move_intent_walk = true; // hold the fire key
            player_move_tick(&mut g, &gothic_jvm::VirtualClock::new(0));
            hp_mid = (g.canvas.npc_entities[0][12] & 0xFFFF) as i16 as i32;
            if hp_mid < hp0 {
                break;
            }
        }
        assert!(
            hp_mid < hp0,
            "the player's melee hit lowered the target HP: {hp0} -> {hp_mid}"
        );

        // Keep firing until the target is lethal.
        for _ in 0..120 {
            if ((g.canvas.npc_entities[0][12] & 0xFFFF) as i16 as i32) <= 0 {
                break;
            }
            g.canvas.move_intent_walk = true;
            player_move_tick(&mut g, &gothic_jvm::VirtualClock::new(0));
        }
        assert!(
            ((g.canvas.npc_entities[0][12] & 0xFFFF) as i16 as i32) <= 0,
            "the player drove the target's HP lethal"
        );

        // The next AI tick despawns the dead target (the inc-17 D32 dead path).
        crate::npc::update_npcs(&mut g, &gothic_jvm::VirtualClock::new(0));
        assert_ne!(
            g.canvas.npc_entities[0][13] & 2,
            0,
            "the killed target is marked passive (col13 & 2)"
        );
        assert_ne!(
            g.canvas.npc_entities[0][3] & 0x8000,
            0,
            "the killed target is hidden from the AI (col3 & 0x8000)"
        );
        assert_eq!(
            g.canvas.active_enemy_count, 0,
            "active_enemy_count decremented on despawn"
        );
        assert_ne!(
            g.canvas.enemies_killed_mask[1] & (1 << 0),
            0,
            "the persistent kill-bit for npc 0 on map 1 is set"
        );

        // R3 caused-by control: never firing leaves the target untouched and alive.
        let mut g2 = game_player_attacks_target();
        for _ in 0..150 {
            // move_intent_walk left false — no fire.
            player_move_tick(&mut g2, &gothic_jvm::VirtualClock::new(0));
        }
        assert_eq!(
            (g2.canvas.npc_entities[0][12] & 0xFFFF) as i16 as i32,
            20,
            "without firing the target keeps full HP (R3)"
        );
        assert_eq!(
            g2.canvas.npc_entities[0][13] & 2,
            0,
            "without firing the target never despawns (R3)"
        );
    }
}
