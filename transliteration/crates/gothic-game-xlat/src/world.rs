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

use crate::game::{EntityRef, EntitySource, Game};
use crate::jio::ByteSource;
use crate::shell_random::{random_below, random_in_range};
use gothic_jvm::{java_div, java_rem, JavaError};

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

/// `c.a:([I)[I` — `entity_descriptor`. Returns the definition-table row an
/// entity/placement record points at, selected by the first set def-flag bit in
/// `row[3]`. The def index is `row[4]` for every table except `npc_defs` (bit 32),
/// which is keyed by the creature def slot `row[11]`. `None` mirrors the Java
/// `null` when no def flag is set. Field homes resolved by descriptor + the
/// `read_def_*` write targets (R4): bit 32 `c.f112a` = `npc_defs`, 64 `c.f113e` =
/// `def_e`, 128 `c.f114p` = `def_p`, 256 `c.r` = `def_r`, 512 `c.f117c` = `def_c`,
/// 4096 `c.f119w` = `def_w`, 8192 `c.h` = `def_h`, 1024 `c.u` = `def_u`.
fn entity_descriptor<'a>(g: &'a Game, row: &[i32]) -> Option<&'a Vec<i32>> {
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
fn roll_placement_loot(g: &mut Game, row: &mut [i32]) {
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
fn apply_placement_category_def(g: &mut Game, i2: i32, z2: bool, row: &mut [i32]) {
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
fn random_door_mask(g: &mut Game, i2: i32) -> i32 {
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
fn entity_row(g: &Game, r: EntityRef) -> &Vec<i32> {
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
fn entity_row_mut(g: &mut Game, r: EntityRef) -> &mut Vec<i32> {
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
fn entity_point(row: &[i32]) -> [i32; 2] {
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

/// `a.a:([III)V` — place an entity at tile `(i2, i3)`. Unlinks it first if already
/// linked (`0x2`, only on re-placement — a boundary), writes the packed position
/// to col 0, then links it into the spatial grids if the tile is in bounds.
fn place_entity(g: &mut Game, er: EntityRef, i2: i32, i3: i32) {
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
fn link_entity(g: &mut Game, er: EntityRef) {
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

/// `c.b:([I)I` (jadx `int b(int[])`) — the occupancy anchor tile of an entity,
/// packed `lo | hi<<16`. Bit-`0x10` rows use a fixed `(-1024, -2048)` sub-tile
/// offset; every other row offsets by its def bounding-box origin (col 2 of
/// [`entity_descriptor`]). The `(iArr[4]+off) >> 11` narrows the fixed-point anchor
/// into occupancy-grid tile units. R8 shape `[iand,iand,i2s,iand,ishr,i2s,iadd,
/// iadd,ishr,i2s,iand,ishr,i2s,ishl,iand,ior]`: each `(short)` is `as i16 as i32`,
/// `>> 11` is `ishr`, the `iArr[4]+s2` widen-add is `wrapping_add`.
fn occupancy_tile(g: &Game, row: &[i32]) -> i32 {
    let (s2, s3);
    if row[3] & 16 != 0 {
        s2 = -1024i32;
        s3 = -2048i32;
    } else {
        // a(iArr): the def descriptor — always present for a row that reaches here
        // (bit 0x10 clear ⇒ a def-flag bit is set), matching the Java non-null deref.
        let desc = entity_descriptor(g, row).expect("occupancy_tile: entity has no def row");
        s2 = (desc[2] & 0xFFFF) as i16 as i32;
        s3 = ((desc[2] & MASK_HI) >> 16) as i16 as i32;
    }
    let lo = ((row[4].wrapping_add(s2) >> 11) as i16 as i32) & 0xFFFF;
    let hi = (((row[5].wrapping_add(s3) >> 11) as i16 as i32) << 16) & MASK_HI;
    lo | hi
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
fn register_in_occupancy_grid(g: &mut Game, er: EntityRef, z2: bool) {
    if g.canvas.tile_render.is_empty() {
        return; // S == null
    }
    let row = entity_row(g, er).clone(); // iArr — a reference view; copy for the def reads
    let i2 = row[3];
    let dim0 = g.world.dim0;
    let dim1x2 = g.world.dim1.wrapping_mul(2);
    let dim0x2 = dim0.wrapping_mul(2);

    if i2 & 16 != 0 {
        let ib = occupancy_tile(g, &row);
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
        let ib2 = occupancy_tile(g, &row);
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

/// `a.b:([I)V` (jadx `m34b`) — unlink a placed entity from `f59a` before it is
/// re-placed. Reached only when an entity is registered a second time (movement /
/// AI), never in the fresh build (each row is placed once; the `0x2` link bit is
/// set only by [`link_entity`]). Recorded boundary — the AI/movement increment.
fn unlink_entity(_g: &mut Game, _er: EntityRef) {
    boundary!("a.m34b unlink-from-spatial-grid (entity re-registration; AI increment)")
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
/// entity table ([`build_entity_table`] `a.o`) are ported. Only the tail after
/// `a.o` ([`finish_build_level`] — `c.m71f`/`c.m75e`/`a.l`/… + region track) is a
/// recorded boundary, so a live `build_level` constructs the full world (tiles,
/// occupancy, entities in the spatial grid) and then reaches that tail.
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
    alloc_camera_tile_buffer(g); // c.K() — collapsed (D28)
    build_table_j(g); // c.n()
    build_table_o(g); // c.T()
    build_table_v(g); // c.j()
    alloc_entity_spatial_grid(g); // f();  — a.f()
    build_entity_table(g); // o();  — a.o()
    finish_build_level(g, n2, n3); // b.f96a = 50 … region track — boundary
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
/// Every target (`X`/`f134s` camera tile extents, `f132a`/`f133a` the mutable
/// buffer Image + its Graphics, `H`/`af`/`f135a` scroll scratch) is unmodeled
/// render state, so this collapses to a no-op (D28): a device-Image tile cache
/// belongs to the render increment (gothic-me has no mutable
/// `Image.createImage(w, h)` yet), and none of these fields affect the constructed
/// world the level build produces.
fn alloc_camera_tile_buffer(_g: &mut Game) {}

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

/// `c.T:()V` — allocate the `table_o` build table (`c.o: new int[8][13]`), every
/// cell -1 with col 3 = 0. The companion short table `f127b` (`new short[8][60]`)
/// and the counter `f250w` are unmodeled and collapse (D28). shape `[iinc,iinc]`.
fn build_table_o(g: &mut Game) {
    let mut t = vec![vec![-1i32; 13]; 8];
    for row in t.iter_mut() {
        row[3] = 0;
    }
    g.canvas.table_o = t;
}

/// `c.j:()V` — (re)initialize the `table_v` build table. Allocates `c.f244v`
/// (`new int[10][11]`, all 0) on the first build only (`f244v == null`; the
/// companion `f245m` is unmodeled, D28), then on every build re-seeds cols 6/0/4/5
/// = -1 and col 3 = 0 (the other cols stay 0). shape `[iinc]`.
fn build_table_v(g: &mut Game) {
    if g.canvas.table_v.is_empty() {
        g.canvas.table_v = vec![vec![0i32; 11]; 10]; // f244v = new int[10][11]
    }
    for row in g.canvas.table_v.iter_mut() {
        row[6] = -1;
        row[0] = -1;
        row[4] = -1;
        row[5] = -1;
        row[3] = 0;
    }
}

/// `build_level` tail boundary: everything after `a.o()` — `c.m71f`/`c.m75e`/`a.l`,
/// the remaining ~12 `c.*` builders, the extra progress steps and the region track.
fn finish_build_level(_g: &mut Game, _n2: i32, _n3: i32) {
    boundary!("build_level tail after a.o: c.m71f/m75e/a.l + ~12 c.* builders + region track")
}

/// `a.c:(III)V` — `load_map`. The map-load entry `b.run` calls. The guard, the
/// `w[11] != map` transition, the progress/`w[11]` writes, and the `a.a()`/`a.q()`
/// world/table resets are ported and RUNTIME-LIVE; the pack read and the two
/// post-build enqueues are the surviving boundaries. The driver call
/// ([`build_level`]) has a production caller.
pub fn load_map(g: &mut Game, n: i32, n2: i32, n3: i32) {
    // if ((short)(c.w[12] & 0xFFFF)) <= 0 return;
    if ((g.canvas.player_state[12] & 0xFFFF) as i16) <= 0 {
        return;
    }
    // if (c.w[11] != n) { if (n == 14) c.w[0] = 2031633; c.m133e(3); }
    if g.canvas.player_state[11] != n {
        if n == 14 {
            g.canvas.player_state[0] = 2031633;
        }
        load_map_enter_loading_state(g);
    }
    reset_world_nav_caches(g); // a.a()
    reset_level_tables(g); // a.q()
    g.level_load_task.progress_percent = 0; // b.f96a = 0
    g.canvas.player_state[11] = n; // c.w[11] = n
    load_map_read_and_build(g, n, n2, n3);
}

/// `load_map`'s `try { … } catch (Exception) { close }` body — RUNTIME-LIVE. Opens
/// the `"d"` pack from the resources map (D1: `getResourceAsStream("d")`), runs the
/// oracle-verified [`read_pack_header`] + [`read_map_section`] into `tile_map`
/// (`b = a(i2, dis)`), the collapsed blob-event rebuild ([`rebuild_blob_events`],
/// `c.o`), and [`build_level`]. Any [`JavaError`] (missing `"d"` ⇒ the swallowed
/// `getResourceAsStream` NPE; a truncated pack ⇒ EOF; map not found ⇒ null grid)
/// models the Java `catch (Exception)`: the stream is closed (a no-op here) and the
/// partial state left in place (R10, no panic). The two post-build enqueues stay a
/// boundary ([`load_map_enqueue`]) but are downstream of `build_level`'s
/// `finish_build_level` tail boundary, so a live build reaches the tail first.
fn load_map_read_and_build(g: &mut Game, n: i32, n2: i32, n3: i32) {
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
    rebuild_blob_events(g); // c.o() — collapsed (D28)
    build_level(g, n2, n3); // c(i3, i4) -> reaches finish_build_level (tail boundary)
    load_map_enqueue(g, n2, n3); // c.a(2,…); c.a(18,…) — boundary (tail hit first)
}

/// `c.o:()V` — rebuild the blob-event list `f237a` from `placement_blobs` (`f199b`)
/// via a bytecode opcode walk. `f237a` is an unmodeled event Vector consumed only by
/// the unported sim, and [`read_placement_blobs`] already parses the blob bytes
/// byte-exactly, so this collapses to a no-op (D28).
fn rebuild_blob_events(_g: &mut Game) {}

/// `load_map` boundary: `c.m133e(3)` enters the loading state (the `c` state machine).
fn load_map_enter_loading_state(_g: &mut Game) {
    boundary!("load_map: c.m133e(3) enter-loading state (c state machine)")
}

/// `a.a:()V` — reset the World's tile-navigation / collision scratch caches
/// (`f72a`/`f73b`/`f74e`/`w`/`f75a`/`f76b`/`f91j`/`f92i`/`f93m`/`f94g`). Every
/// target is an unmodeled pathfinding/collision cache, so this is the collapsed
/// no-op (D28) — no modeled state changes; the trailing `System.gc()` is a no-op
/// (D7). Runs first in `load_map`.
fn reset_world_nav_caches(_g: &mut Game) {}

/// `a.q:()V` — reset the per-level tables before a fresh load. Clears every modeled
/// world-construction table (via the sub-methods `c.F`/`c.W`/`a.i`/`a.e` and the
/// direct nulls) and evicts the non-persistent sprite caches (`c.G`), reproducing
/// the Java field-by-field. The unmodeled clears — the tooltip/scratch strings
/// (`c.J`/`c.c`/`c.O`), the model/animation page caches (`c.ab`), the camera tile
/// buffer (`c.D`), the blob-event vector (`c.aa`), the extra `c.Q` table, and the
/// `f221q`/`f206t`/`f201k`/`f246s` flags — collapse to no-ops (D28). `System.gc()`
/// is a no-op (D7).
fn reset_level_tables(g: &mut Game) {
    // c.J(); c.c(); — unmodeled tooltip/scratch (D28).
    g.canvas.table_j = Vec::new(); // c.F(): j = null (table_j)
    g.canvas.table_o = Vec::new(); // c.W(): o = null (table_o); f127b unmodeled
    g.world.entity_spatial_grid = Vec::new(); // a.i(): f59a = null
    g.world.entities = Vec::new(); // a.e(): d = null (master entity table)
    reset_sprite_caches(g); // c.G(): evict non-persistent sprite frames/regions
                            // c.ab(); c.O(); c.D(); c.aa(); — unmodeled caches (D28).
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
                                             // c.Q = null — unmodeled (D28).
    g.world.tally_c = 0; // f57c = 0
    g.world.tally_e = 0; // E = 0
    g.canvas.placement_blobs = Vec::new(); // c.f199b
    g.canvas.trigger_table = Vec::new(); // c.f200t
    g.canvas.player_state[11] = -1; // c.w[11] = -1
    g.canvas.region_music_track = 3; // c.ad = 3
                                     // c.f221q/f206t = false; c.f201k[*][0] = 0; — unmodeled (D28).
    g.world.placement_item_count = 0; // j = 0
                                      // c.f246s = false; — unmodeled (D28).
    g.canvas.scripted_input_lock = false; // c.p = false
                                          // System.gc() — no-op (D7).
}

/// `c.G:()V` (modeled part) — evict the frame/region caches of every non-persistent
/// sprite. `f175b[(i*11)+9] & 2` (a `sprite_meta` keep bit) marks a persistent
/// sprite; the rest have their `sprite_frames` (`f177a`) and `sprite_regions`
/// (`f176c`) nulled. The `f178j` load-request bitmask and the `f183f`/`f184b`
/// scratch `c.G` also touches are unmodeled and collapse (D28).
fn reset_sprite_caches(g: &mut Game) {
    for i3 in 0..g.canvas.sprite_frames.len() {
        if g.canvas.sprite_meta[i3 * 11 + 9] as i32 & 2 == 0 {
            g.canvas.sprite_frames[i3] = None; // f177a[i3] = null
            g.canvas.sprite_regions[i3] = None; // f176c[i3] = null
        }
    }
}

/// `load_map` boundary: the two post-build canvas ops `c.a(2,…)` / `c.a(18,…)` —
/// `c.a:(IIIIIZ)Z`, the trigger-fire scan over `f200t` that activates a trigger slot
/// (`f201k`, unmodeled) and reaches the sim (`c.m101g`). Unreached on the live path
/// (`build_level`'s `finish_build_level` tail boundary fires first).
fn load_map_enqueue(_g: &mut Game, _n2: i32, _n3: i32) {
    boundary!("load_map: c.a(2,…) + c.a(18,…) post-build canvas ops")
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
        // The ten placement sub-tables (read_placement_tables) after the tile
        // table: an all-empty body is ten zero count bytes (each parser reads a
        // zero count and builds no records), consumed to the section boundary.
        body.extend_from_slice(&[0i8; 10]);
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
        // with the map slot (w[11]=0) differing from the requested map (3),
        // execution proceeds into the enter-loading-state (c.m133e) boundary.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.player_state = vec![0i32; 55];
        g.canvas.player_state[12] = 1; // low short 1 > 0
        load_map(&mut g, 3, 10, 20);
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

        load_map(&mut g, 3, 10, 20); // must not panic (missing "d" swallowed)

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
        g.canvas.npc_entities = vec![npc];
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

        reset_level_tables(&mut g);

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
    fn build_level_constructs_world_then_reaches_tail_boundary() {
        // A live build_level runs the terrain builders (c.V + the c.n/c.T/c.j
        // tables) and the entity table, then reaches the finish_build_level tail
        // boundary. catch_unwind proves the boundary is the LAST step and the world
        // is fully constructed before it.
        use std::panic::{catch_unwind, AssertUnwindSafe};
        let mut g = setup_small_world();
        g.world.tile_map = vec![vec![0i32; 4]; 4]; // 4x4 floor grid for c.V
        g.world.rebuild_tiles = false; // c.S stays null -> occupancy early-returns
        let res = catch_unwind(AssertUnwindSafe(|| build_level(&mut g, 10, 20)));
        assert!(res.is_err(), "build_level must reach the tail boundary");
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
    fn reset_sprite_caches_keeps_persistent_evicts_rest() {
        // c.G: sprite_meta bit 0x2 at short offset 9 keeps a sprite's frame/region
        // caches; the rest are evicted. R3: the keep bit alone decides eviction.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.sprite_meta = vec![0i16; 22]; // two sprites, 11 shorts each
        g.canvas.sprite_meta[9] = 2; // sprite 0 persistent (keep bit set)
        g.canvas.sprite_meta[11 + 9] = 0; // sprite 1 evictable
        g.canvas.sprite_frames = vec![Some(vec![None]), Some(vec![None])];
        g.canvas.sprite_regions = vec![Some(vec![0i16]), Some(vec![0i16])];

        reset_sprite_caches(&mut g);
        assert!(g.canvas.sprite_frames[0].is_some()); // persistent kept
        assert!(g.canvas.sprite_regions[0].is_some());
        assert!(g.canvas.sprite_frames[1].is_none()); // evicted
        assert!(g.canvas.sprite_regions[1].is_none());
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
}
