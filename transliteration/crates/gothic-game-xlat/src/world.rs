//! `a` (World) — the `"d"`-pack loader and the level tile/def tables.
//!
//! Implementation #1: strict transliteration. Provably the same program as the
//! recovered Java, NOT idiomatic Rust — do not refactor (docs/TRANSLITERATION.md).
//! Source: class `a` (jadx/cfr `a.java`), the resource-`"d"` reader driven by
//! `load_map` (`a.c:(III)V`) and `try_load_map` (`a.a:(III)Z`).
//!
//! ## What this increment ports (the pure `d`-pack parse surface)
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
//! ## The placement decode (increment 8 — retiring D16 in part)
//!
//! `read_placement_tables` (`a.b:(DIS)V`) sequences ten per-map sub-parsers over
//! the map body after the tile table. Increment 8 ports the six that do not reach
//! the `c` simulation's spatial/def-lookup layer: `read_placement_creatures`
//! (`a.f`, with its one helper `creature_init` = `c.c:(I)I`),
//! `read_placement_objects` (`a.g`), `read_placement_items` (`a.a:(DIS)V`),
//! `read_placement_markers` (`a.n`), `read_placement_triggers` (`a.k`), and
//! `read_placement_blobs` (`a.j`). They fill the runtime placement tables and the
//! tallies that size them. The `level_build` oracle drives the ported prefix over
//! the real `"d"` pack (`tests/level_build.rs`).
//!
//! ## Recorded boundaries (increment 9+ — the `c` simulation)
//!
//! - `read_placement_tables` (`a.b:(DIS)V`) is **not yet wired**: its 4th–7th
//!   callees — `read_placement_category` (`a.a:(DIS,I)V`, needs the per-record
//!   helper `a.a:(IZ[I)V` → `c.a([I)[I` + `c.m49c`) and `read_placement_exits`
//!   (`a.h`, needs `c.m98a`/`c.m114h`/`HG.e` + the sprite-meta table) — are
//!   unported and interleave between the ported ones in stream order, so the full
//!   sequence cannot run byte-exactly until they land. It stays the D16 no-op, so
//!   `read_map_section` returns its tile table unchanged; the ported sub-parsers
//!   are called directly by the oracle. Increment 9 ports category + exits, wires
//!   `read_placement_tables`, and asserts whole-body byte-exact consumption.
//! - `build_entity_table` (`a.o:()V`), `build_level` (`a.c:(II)V`), the level-
//!   build tail of `load_map`, `try_load_map` (the procedural generator, which
//!   never opens `"d"`), and `map_exists` (`a.a:(I)Z`) call deep into `c` (the
//!   spatial grid `c.b:([IZ)V`, ~20 `c.*` builders); recorded boundaries (D17).

use crate::game::Game;
use crate::jio::ByteSource;
use crate::shell_random::random_below;
use gothic_jvm::{java_div, JavaError};

/// A recorded boundary: a translated method whose deep callees pull in the `c`
/// simulation (increment 4+). Panics if executed, exactly like [`crate::stubs`].
macro_rules! boundary {
    ($name:literal) => {
        unimplemented!(concat!(
            "boundary: ",
            $name,
            " — deep `c` simulation / procedural generator (increment 4+); \
             the d-pack parse surface it fronts is ported and oracle-verified"
        ))
    };
}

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
/// The `read_placement_tables` (`a.b`) call after the tile table is a recorded
/// NO-OP boundary (D16); the method returns the tile table on the next line, so
/// the returned grid is unaffected.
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
            read_placement_tables(g, dis); // a.b — still the D16 no-op (not yet wired)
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
fn clear_placement_table(table: &mut [Vec<i32>]) {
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
fn creature_init(g: &mut Game, i2: usize) -> i32 {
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

/// `a.b:(Ljava/io/DataInputStream;)V` — `read_placement_tables`. RECORDED BOUNDARY
/// (D16), still a NO-OP. It calls its ten sub-parsers in stream order —
/// `f, g, a(DIS), a(DIS,0), a(DIS,1), h, a(DIS,2), n, k, j`. Increment 8 ported
/// six of them (`f/g/a(DIS)/n/k/j`, exposed as `read_placement_*`), but the 4th–7th
/// (`read_placement_category` `a.a:(DIS,I)V`, thrice, and `read_placement_exits`
/// `a.h`) are unported and interleave BEFORE `n/k/j`, so the full sequence cannot
/// be wired byte-exactly yet. Left a no-op: [`read_map_section`] returns its tile
/// table on the line immediately after this call, so the returned grid is
/// unchanged; the oracle drives the ported prefix directly from that cursor.
/// Wiring (and whole-body byte-exact consumption) lands with category + exits in
/// increment 9.
pub fn read_placement_tables(_g: &mut Game, _dis: &mut ByteSource) {
    // Intentionally empty — see the doc comment (D16); category (a.a:(DIS,I)V) and
    // exits (a.h) must be ported before the ten-parser sequence can be wired.
}

// ===========================================================================
// Recorded boundaries into the `c` simulation / procedural generator (D17).
// ===========================================================================

/// `a.o:()V` — `build_entity_table`. RECORDED BOUNDARY: assembles the master
/// entity table `a.d` from the placement tables (`c.q/c.i/c.n/…`, filled by the
/// deferred `a.b` sub-parsers) and stamps derived ids via the combat helpers
/// `a.b:([I)I` / `a.a:([I II)V`. Deferred to increment 4/5.
pub fn build_entity_table(_g: &mut Game) {
    boundary!("a.build_entity_table")
}

/// `a.c:(II)V` — `build_level`. RECORDED BOUNDARY: allocates the tile render
/// buffer `c.S` and runs the ~20 `c.*` level builders, stepping PROGRESS_PERCENT
/// 25 -> 100 and selecting the region music track. Deferred to increment 4.
pub fn build_level(_g: &mut Game, _n2: i32, _n3: i32) {
    boundary!("a.build_level")
}

/// `a.c:(III)V` — `load_map`. The map-load entry `b.run` calls. The early guard is
/// ported faithfully; the rest (`c.e(3)`, `a.q()` reset, then `read_pack_header` +
/// `read_map_section`, then `c.o()` + `build_level` + `c.a(…)`) drives deep into
/// the `c` simulation (D17). Retires the `stubs::load_map` panic-stub: the guard
/// path now executes, which is the path a `b.run` load test takes.
pub fn load_map(g: &mut Game, _n: i32, _n2: i32, _n3: i32) {
    // if ((short)(c.w[12] & 0xFFFF) <= 0) return;
    if ((g.canvas.player_state[12] & 0xFFFF) as i16) <= 0 {
        return;
    }
    boundary!("a.load_map (post-guard: c.e/a.q/build_level pull in the c sim)")
}

/// `a.a:(III)Z` — `try_load_map`. RECORDED BOUNDARY: this is the PROCEDURAL MAP
/// GENERATOR (`c.l`, `a.a(L,I)`, `a.c()/a.j()/a.d()/a.k()/a.h()/…`); it never
/// opens the `"d"` pack. Reached only by `b.run`'s saved-spawn branch. Deferred to
/// a later increment; retires the `stubs::try_load_map` panic-stub in place.
pub fn try_load_map(_g: &mut Game, _n: i32, _n2: i32, _n3: i32) -> bool {
    boundary!("a.try_load_map (procedural map generator)")
}

/// `a.a:(I)Z` — `map_exists`. RECORDED BOUNDARY: opens `"d"`, then preloads every
/// map section at index >= 53 into `a.a`/`a.b`, calling `a.q()` (which resets a
/// dozen `c.*` tables) each pass. Deferred to increment 4.
pub fn map_exists(_g: &mut Game, _n: i32) -> bool {
    boundary!("a.map_exists")
}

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
        body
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
        load_map(&mut g, 3, 10, 20); // must not panic
    }

    #[test]
    #[should_panic(expected = "boundary")]
    fn load_map_past_the_guard_hits_the_c_boundary() {
        // R3 control: a positive slot-12 low short proves the guard has teeth —
        // execution proceeds into the recorded c-simulation boundary.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.player_state = vec![0i32; 55];
        g.canvas.player_state[12] = 1; // low short 1 > 0
        load_map(&mut g, 3, 10, 20);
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
}
