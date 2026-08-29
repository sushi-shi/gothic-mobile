//! The procedural OVERWORLD map generator (`a.m45a` and its callee tree,
//! batch 9) — the wilderness maps the travel-confirm arm 102 loads between the
//! campaign's `"d"`-pack levels. `try_load_map` (`a.a:(III)Z`) drives the whole
//! pipeline: the slot-3 autosave, the world teardown, the 32×32 cellular-automata
//! terrain carve (river/road/patch smoothing), the tile bake over the
//! `AUTOTILE_VARIANTS`/`AUTOTILE_NEIGHBOR_MAP` tables, the town stamp, the `"d"`-template
//! stitching (`map_exists` preloads the sections ≥ 53 once), the spawn pick, the
//! wilderness-party creature scatter, the exit/shop stocking, the border
//! triggers, and the shared [`crate::world::build_level`] tail.
//!
//! Every RNG draw threads the ONE shell RNG (`HG.e`/`HG.b`) in the retail draw
//! order; the grids live on [`crate::game::World`] (`gen_*`), the `"d"` template
//! preloads in `template_grids`/`template_exits`.

use crate::game::Game;
use crate::jio::ByteSource;
use gothic_jvm::{ishr, Clock};

/// `a.c: [[I` (jadx `f68c`) — the per-terrain-row template COUNT table: row =
/// the terrain family, cols = the per-column section counts of the `"d"` pack's
/// ≥ 53 template sections. Verbatim from the recovered `a.<clinit>` literal.
pub(crate) const TEMPLATE_COUNTS: [&[i32]; 14] = [
    &[0, 0],
    &[0, 0],
    &[11, 15, 8],
    &[0, 0],
    &[0, 0],
    &[0, 0],
    &[0, 2],
    &[0, 0],
    &[10, 9, 13],
    &[0, 0],
    &[1, 6, 5, 6],
    &[0, 0],
    &[0, 0],
    &[0, 5],
];

/// `a.a: [B` (jadx `f69a`) — the 14-terrain × 6 tile LUT the bake reads:
/// `[.., .., .., .., edgeLutRow@4, cornerFlag@5]` with cols 0-3 the tile ids the
/// edge form selects. Verbatim `a.<clinit>` literal.
pub(crate) const AUTOTILE_VARIANTS: [i8; 84] = [
    -1, -1, -1, -1, 0, 0, -1, -1, -1, -1, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 0, 0, 3, 0, 23, 23, 24, 1,
    1, 0, 9, 10, 11, 23, 2, 0, 2, 2, 2, 2, 3, 0, 2, 2, 2, 2, 3, 0, 17, 15, 16, 2, 0, 1, 12, 12, 12,
    12, 0, 1, 4, 2, 3, 0, 0, 1, 1, 1, 1, 1, 0, 1, 33, 31, 32, 33, 0, 1, 6, 6, 6, 6, 0, 1,
];

/// `a.c: [[B` (jadx `f70c`) — the 4-row × 32 EDGE-form LUT: for a tile-LUT row's
/// `edgeLutRow`, `[form*2]` picks the page column and `[form*2 + 1]` the tile-id
/// slot (3 = "erodable edge" for the `m39d` pass). Verbatim `a.<clinit>` literal.
pub(crate) const AUTOTILE_NEIGHBOR_MAP: [[i8; 32]; 4] = [
    [
        0, 3, 0, 3, 0, 3, 1, 2, 0, 3, 0, 3, 3, 2, 5, 1, 0, 3, 0, 2, 0, 3, 0, 1, 2, 2, 6, 1, 2, 1,
        0, 0,
    ],
    [
        0, 3, 0, 3, 0, 3, 1, 2, 0, 3, 0, 3, 3, 2, 0, 0, 0, 3, 0, 2, 0, 3, 0, 0, 2, 2, 0, 0, 0, 0,
        0, 0,
    ],
    [
        0, 3, 0, 1, 0, 3, 0, 1, 2, 1, 0, 0, 2, 1, 0, 0, 0, 3, 0, 1, 0, 3, 0, 1, 2, 1, 0, 0, 2, 1,
        0, 0,
    ],
    [
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0,
    ],
];

/// `a.b: [B` (jadx `f71b`) — the 16-entry CORNER-form LUT the form-15 bake
/// consults (`f71b[e(x,y) ^ 15]`). Verbatim `a.<clinit>` literal.
pub(crate) const AUTOTILE_CORNER_MAP: [i8; 16] = [0, 3, 1, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0];

/// `HG.e(n)` — the shared shell RNG draw.
fn e(g: &mut Game, n: i32) -> i32 {
    crate::shell_random::random_below(g, n)
}

/// `a.m36a:(IIII)I` — count the cells equal to `i4` in the `(i5 | 1)`-shaped
/// neighbourhood of `(i2, i3)` (odd `i5`: the full box; even: the plus/cross),
/// clamping out-of-range probes to the border cell.
fn count_neighbors(g: &Game, i2: i32, i3: i32, i4: i32, i5: i32) -> i32 {
    let cells = &g.world.gen_cells;
    let h = cells.len() as i32;
    let w = cells[0].len() as i32;
    let i6 = i3.wrapping_sub(ishr(i5, 1)).wrapping_sub(1);
    let i7 = i2.wrapping_add(ishr(i5, 1)).wrapping_add(1);
    let i8 = i3.wrapping_add(ishr(i5, 1)).wrapping_add(1);
    let mut i9 = 0;
    let mut i10 = i2.wrapping_sub(ishr(i5, 1)).wrapping_sub(1);
    while i10 <= i7 {
        let mut i11 = i6;
        while i11 <= i8 {
            let mut x = i10;
            let mut y = i11;
            if (i5 & 1) != 0 || x == i2 || y == i3 {
                if x < 0 {
                    x = 0;
                }
                if x >= w {
                    x = w - 1;
                }
                if y < 0 {
                    y = 0;
                }
                if y >= h {
                    y = h - 1;
                }
                if cells[y as usize][x as usize] as i32 == i4 {
                    i9 += 1;
                }
            }
            i11 += 1;
        }
        i10 += 1;
    }
    i9
}

/// `a.m37c:(II)I` — the effective cell value at `(x, y)`: the raw cell, bumped
/// `+1` when the full 3×3 box is uniform (the "interior" variant of a terrain).
fn cell_at(g: &Game, i2: i32, i3: i32) -> i32 {
    let i4 = g.world.gen_cells[i3 as usize][i2 as usize] as i32;
    if count_neighbors(g, i2, i3, i4, 1) == 9 {
        return i4 + 1;
    }
    i4
}

/// `a.a:(III)I` — the 4-bit EDGE form of `(x, y)` against value `i4` (bit 1
/// west, 2 north, 4 east, 8 south; the map border counts as matching).
fn edge_form_of(g: &Game, i2: i32, i3: i32, i4: i32) -> i32 {
    let w = g.world.gen_cells[0].len() as i32;
    let h = g.world.gen_cells.len() as i32;
    let mut i5 = 0;
    if i2 == 0 || cell_at(g, i2 - 1, i3) == i4 || (cell_at(g, i2 - 1, i3) & -2) == i4 {
        i5 = 1;
    }
    if i3 == 0 || cell_at(g, i2, i3 - 1) == i4 || (cell_at(g, i2, i3 - 1) & -2) == i4 {
        i5 |= 2;
    }
    if i2 == w - 1 || cell_at(g, i2 + 1, i3) == i4 || (cell_at(g, i2 + 1, i3) & -2) == i4 {
        i5 |= 4;
    }
    if i3 == h - 1 || cell_at(g, i2, i3 + 1) == i4 || (cell_at(g, i2, i3 + 1) & -2) == i4 {
        i5 |= 8;
    }
    i5
}

/// `a.d:(II)I` — the edge form at `(x, y)` against its own effective value.
fn edge_form(g: &Game, i2: i32, i3: i32) -> i32 {
    edge_form_of(g, i2, i3, cell_at(g, i2, i3))
}

/// `a.b:(III)I` — the 4-bit CORNER form (NW=1, SW=8, NE=2, SE=4; borders fold).
fn corner_form_of(g: &Game, i2: i32, i3: i32, i4: i32) -> i32 {
    let w = g.world.gen_cells[0].len() as i32;
    let h = g.world.gen_cells.len() as i32;
    let mut i5 = 0;
    if i2 == 0 {
        i5 = 9;
    } else {
        if i3 == 0 || cell_at(g, i2 - 1, i3 - 1) == i4 || (cell_at(g, i2 - 1, i3 - 1) & -2) == i4 {
            i5 = 1;
        }
        if i3 == h - 1
            || cell_at(g, i2 - 1, i3 + 1) == i4
            || (cell_at(g, i2 - 1, i3 + 1) & -2) == i4
        {
            i5 |= 8;
        }
    }
    if i2 == w - 1 {
        i5 = i5 | 2 | 4;
    } else {
        if i3 == 0 || cell_at(g, i2 + 1, i3 - 1) == i4 || (cell_at(g, i2 + 1, i3 - 1) & -2) == i4 {
            i5 |= 2;
        }
        if i3 == h - 1
            || cell_at(g, i2 + 1, i3 + 1) == i4
            || (cell_at(g, i2 + 1, i3 + 1) & -2) == i4
        {
            i5 |= 4;
        }
    }
    i5
}

/// `a.e:(II)I` — the corner form at `(x, y)` against its own effective value.
fn corner_form(g: &Game, i2: i32, i3: i32) -> i32 {
    corner_form_of(g, i2, i3, cell_at(g, i2, i3))
}

/// `a.a:(IIIIIIIII)V` — the two-phase cellular-automata GROW: phase 1 turns
/// every `i2` cell whose `i5`-shaped neighbourhood holds ≥ `i6` of `i3` into
/// `i4` (through the swap buffer); then `i10` passes turn `i2` cells with
/// ≥ `i8` of `i4` in the `i7` shape into `i4` on a 1-in-`i9` roll.
#[allow(clippy::too_many_arguments)]
fn automata_grow(
    g: &mut Game,
    i2: i32,
    i3: i32,
    i4: i32,
    i5: i32,
    i6: i32,
    i7: i32,
    i8: i32,
    i9: i32,
    i10: i32,
) {
    let h = g.world.gen_cells.len();
    let w = g.world.gen_cells[0].len();
    for i11 in 0..h {
        for i12 in 0..w {
            if g.world.gen_cells[i11][i12] as i32 != i2 {
                g.world.gen_cells_swap[i11][i12] = g.world.gen_cells[i11][i12];
            } else if count_neighbors(g, i12 as i32, i11 as i32, i3, i5) >= i6 {
                g.world.gen_cells_swap[i11][i12] = i4 as i8;
            } else {
                g.world.gen_cells_swap[i11][i12] = i2 as i8;
            }
        }
    }
    std::mem::swap(&mut g.world.gen_cells, &mut g.world.gen_cells_swap);
    for _ in 0..i10 {
        for i14 in 0..h {
            for i15 in 0..w {
                if g.world.gen_cells[i14][i15] as i32 != i2 {
                    g.world.gen_cells_swap[i14][i15] = g.world.gen_cells[i14][i15];
                } else if count_neighbors(g, i15 as i32, i14 as i32, i4, i7) >= i8 && e(g, i9) == 0
                {
                    g.world.gen_cells_swap[i14][i15] = i4 as i8;
                } else {
                    g.world.gen_cells_swap[i14][i15] = i2 as i8;
                }
            }
        }
        std::mem::swap(&mut g.world.gen_cells, &mut g.world.gen_cells_swap);
    }
}

/// `a.m38a:(II)V` — replace every `i3` cell with `i2`.
fn replace_cells(g: &mut Game, i2: i32, i3: i32) {
    for row in g.world.gen_cells.iter_mut() {
        for c in row.iter_mut() {
            if *c as i32 == i3 {
                *c = i2 as i8;
            }
        }
    }
}

/// `a.m39d:(II)V` — erode: while any `i3`-valued cell's edge form maps to the
/// LUT slot 3 (a dangling edge), rewrite it to `i2`.
fn erode_edges(g: &mut Game, i2: i32, i3: i32) {
    let mut z2 = true;
    while z2 {
        z2 = false;
        let h = g.world.gen_cells.len();
        let w = g.world.gen_cells[0].len();
        for i4 in 0..h {
            for i5 in 0..w {
                let c = cell_at(g, i5 as i32, i4 as i32);
                if c == i3 {
                    let lut_row = AUTOTILE_VARIANTS[(c * 6 + 4) as usize] as usize;
                    let form = edge_form(g, i5 as i32, i4 as i32);
                    if AUTOTILE_NEIGHBOR_MAP[lut_row][(form << 1) as usize + 1] == 3 {
                        g.world.gen_cells[i4][i5] = i2 as i8;
                        z2 = true;
                    }
                }
            }
        }
    }
}

/// `a.m40e:(II)V` — scatter `i3` random `i2` seeds over the grid.
fn seed_random_cells(g: &mut Game, i2: i32, i3: i32) {
    for _ in 0..i3 {
        let h = g.world.gen_cells.len() as i32;
        let w = g.world.gen_cells[0].len() as i32;
        let y = e(g, h);
        let x = e(g, w);
        g.world.gen_cells[y as usize][x as usize] = i2 as i8;
    }
}

/// `a.c:(Z)V` — carve the RIVER (value 4): a wandering 1-3 wide band across the
/// map (vertical when `z2`), stamping the west/north entry, the centre crossing,
/// and the east/south end into the edge-seed fields.
fn carve_river(g: &mut Game, z2: bool) {
    let (length, length2) = if z2 {
        (
            g.world.gen_cells.len() as i32,
            g.world.gen_cells[0].len() as i32,
        )
    } else {
        (
            g.world.gen_cells[0].len() as i32,
            g.world.gen_cells.len() as i32,
        )
    };
    let mut ie = 1 + e(g, 3);
    let mut ie2 = e(g, ishr(length, 1)).wrapping_add(ishr(length, 2));
    if z2 {
        g.world.gen_west_x = 1;
        g.world.gen_west_y = ie2;
    } else {
        g.world.gen_north_x = ie2;
        g.world.gen_north_y = 1;
    }
    for i2 in 0..length2 {
        if i2 == ishr(length2, 1) {
            if z2 {
                g.world.gen_cross_x = i2;
                g.world.gen_cross_y = ie2;
            } else {
                g.world.gen_cross_x = ie2;
                g.world.gen_cross_y = i2;
            }
        }
        if z2 {
            for i3 in 0..ie {
                g.world.gen_cells[(ie2 - 1 + i3) as usize][i2 as usize] = 4;
            }
        } else {
            for i4 in 0..ie {
                g.world.gen_cells[i2 as usize][(ie2 - 1 + i4) as usize] = 4;
            }
        }
        let ie3 = 1 - e(g, 3);
        if ie2 + ie3 >= ishr(length, 2) && ie2 + ie3 < length - ishr(length, 2) {
            ie2 += ie3;
        }
        let ie4 = 1 - e(g, 3);
        if ie + ie4 >= 1 && ie + ie4 <= 3 {
            ie += ie4;
        }
    }
    if z2 {
        g.world.gen_east_x = g.world.gen_cells[0].len() as i32 - 2;
        g.world.gen_east_y = ie2;
    } else {
        g.world.gen_south_x = ie2;
        g.world.gen_south_y = g.world.gen_cells.len() as i32 - 2;
    }
}

/// `a.a:(Z)V` — carve the ROAD (value 12): a wandering 3-4 wide double-edged
/// band (vertical when `z2`), stamping the west/north entry.
fn carve_road(g: &mut Game, z2: bool) {
    let (length, length2) = if z2 {
        (
            g.world.gen_cells.len() as i32,
            g.world.gen_cells[0].len() as i32,
        )
    } else {
        (
            g.world.gen_cells[0].len() as i32,
            g.world.gen_cells.len() as i32,
        )
    };
    let mut i2 = 3;
    let ie = e(g, ishr(length, 1)).wrapping_add(ishr(length, 2));
    let mut i3 = ie;
    let mut i4 = ie;
    if z2 {
        g.world.gen_west_x = 1;
        g.world.gen_west_y = i3;
    } else {
        g.world.gen_north_x = i3;
        g.world.gen_north_y = 1;
    }
    for i5 in 0..length2 {
        if z2 {
            for i6 in 0..i2 {
                g.world.gen_cells[(i3 - 1 + i6) as usize][i5 as usize] = 12;
            }
            g.world.gen_cells[(i4 - 1) as usize][i5 as usize] = 12;
            g.world.gen_cells[(i4 - 1 + i2 - 1) as usize][i5 as usize] = 12;
        } else {
            for i7 in 0..i2 {
                g.world.gen_cells[i5 as usize][(i3 - 1 + i7) as usize] = 12;
            }
            g.world.gen_cells[i5 as usize][(i4 - 1) as usize] = 12;
            g.world.gen_cells[i5 as usize][(i4 - 1 + i2 - 1) as usize] = 12;
        }
        if (i5 & 1) == 0 {
            i4 = i3;
            if (i5 & 2) == 0 {
                let ie2 = 1 - e(g, 3);
                if i3 + ie2 >= ishr(length, 2) && i3 + ie2 < length - ishr(length, 2) {
                    i3 += ie2;
                }
                let ie3 = 1 - e(g, 3);
                if i2 + ie3 >= 3 && i2 + ie3 <= 4 {
                    i2 += ie3;
                }
            }
        }
    }
}

/// `a.j:()V` (private) — the border wall (value 14) around the whole grid.
fn stamp_border(g: &mut Game) {
    let h = g.world.gen_cells.len();
    let w = g.world.gen_cells[0].len();
    for i2 in 0..h {
        g.world.gen_cells[i2][0] = 14;
        g.world.gen_cells[i2][w - 1] = 14;
    }
    for i3 in 0..w {
        g.world.gen_cells[0][i3] = 14;
        g.world.gen_cells[h - 1][i3] = 14;
    }
}

/// `a.m43a:(III)V` — the terrain CARVE driver: the terrain-patch automata
/// seeds/grows (kind 0), the 1-in-6 road, the river (kind 1/2 by orientation),
/// the base-value rewrite, and the two erosion passes.
fn carve_terrain(g: &mut Game, i2: i32, i3: i32, i4: i32) {
    let h = g.world.gen_cells.len() as i32;
    let w = g.world.gen_cells[0].len() as i32;
    let ie = e(g, ishr(ishr(h.wrapping_add(w), 1), 4)) + 1;
    if i4 != 0 {
        let length = if i4 == 1 {
            let l = ishr(w, 4);
            carve_river(g, true);
            l
        } else {
            let l = ishr(h, 4);
            carve_river(g, false);
            l
        };
        automata_grow(g, 0, 4, 4, 0, 1, 0, 1, 1, 0);
        automata_grow(g, 0, 4, 2, 0, 1, 0, 1, 2, length);
    } else {
        if i3 == 0 {
            let n = e(g, ishr(h.wrapping_mul(w), 7)) + 1;
            seed_random_cells(g, 6, n);
            automata_grow(g, 0, 6, 6, 0, 1, 0, 1, 2, ie);
            let n2 = e(g, ishr(h.wrapping_mul(w), 7)) + 1;
            seed_random_cells(g, 2, n2);
            automata_grow(g, 0, 2, 2, 0, 1, 0, 1, 2, ie);
        }
        if e(g, 6) == 0 {
            if i2 == 0 || i2 == 2 {
                carve_road(g, true);
            } else {
                carve_road(g, false);
            }
        }
    }
    match i3 {
        0 => replace_cells(g, 2, 0),
        1 => replace_cells(g, 8, 0),
        _ => {}
    }
    erode_edges(g, 2, 8);
    erode_edges(g, 2, 4);
}

/// `a.c:()V` — the tile BAKE: every cell's tile word into `gen_tiles` from the
/// LUTs (the low short packs the tile id | the page column << 8; form 15 with a
/// corner flag consults the corner LUT), plus the walk (0x8000) / block
/// (`Integer.MIN_VALUE`) bits by terrain (0/1 walkable).
fn bake_tiles(g: &mut Game) {
    let h = g.world.gen_cells.len();
    let w = g.world.gen_cells[0].len();
    for i2 in 0..w {
        for i3 in 0..h {
            let c = cell_at(g, i2 as i32, i3 as i32);
            let form = edge_form(g, i2 as i32, i3 as i32);
            let lut_row = AUTOTILE_VARIANTS[(c * 6 + 4) as usize];
            let slot = AUTOTILE_NEIGHBOR_MAP[lut_row as usize][((form << 1) + 1) as usize] as i32;
            let page = if form != 15 || AUTOTILE_VARIANTS[(c * 6 + 5) as usize] == 0 {
                AUTOTILE_NEIGHBOR_MAP[lut_row as usize][(form << 1) as usize] as i32
            } else {
                AUTOTILE_CORNER_MAP[(corner_form(g, i2 as i32, i3 as i32) ^ 15) as usize] as i32
            };
            let low = ((AUTOTILE_VARIANTS[(c * 6 + slot) as usize] as i32 | (page << 8)) as i16
                as i32)
                & 0xFFFF;
            g.world.gen_tiles[i3][i2] = low | ((-1i32) << 16 & (0xFFFF0000u32 as i32));
            if c == 0 || c == 1 {
                g.world.gen_tiles[i3][i2] &= !0x8000;
                g.world.gen_tiles[i3][i2] |= i32::MIN;
            } else {
                g.world.gen_tiles[i3][i2] |= 0x8000;
                g.world.gen_tiles[i3][i2] &= i32::MAX;
            }
        }
    }
}

/// `a.d:(I)V` — the TOWN stamp: pick the town terrain by kind (3/9/11), collect
/// every all-`C` 10×10 corner in the map's inner half, choose one at random
/// (`gen_town_x/y`, -1 when none), and flatten it to the border value 14.
fn stamp_town(g: &mut Game, i2: i32) {
    g.world.gen_town_x = -1;
    g.world.gen_town_y = -1;
    match i2 {
        0 => g.world.gen_town_terrain = 3,
        1 => g.world.gen_town_terrain = 9,
        2 => g.world.gen_town_terrain = 11,
        _ => return,
    }
    let c = g.world.gen_town_terrain;
    let w = g.world.gen_cells[0].len() as i32;
    let h = g.world.gen_cells.len() as i32;
    let (x0, x1) = (ishr(w, 2), w - ishr(w, 2));
    let (y0, y1) = (ishr(h, 2), h - ishr(h, 2));
    let mut i3 = 0usize;
    let mut i4 = x0;
    while i4 < x1 - 10 {
        let mut i5 = y0;
        while i5 < y1 - 10 {
            let mut z2 = true;
            'block: for i6 in 0..10 {
                for i7 in 0..10 {
                    if cell_at(g, i4 + i6, i5 + i7) != c {
                        z2 = false;
                        break 'block;
                    }
                }
            }
            if z2 {
                g.world.gen_pick_scratch[i3] = ((i4 as i16 as i32) & 0xFFFF)
                    | ((i5 as i16 as i32).wrapping_shl(16) & (0xFFFF0000u32 as i32));
                i3 += 1;
            }
            i5 += 1;
        }
        i4 += 1;
    }
    if i3 == 0 {
        return;
    }
    let ie = e(g, i3 as i32);
    let pick = g.world.gen_pick_scratch[ie as usize];
    g.world.gen_town_x = (pick & 0xFFFF) as i16 as i32;
    g.world.gen_town_y = ((pick & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
    for i11 in g.world.gen_town_x..g.world.gen_town_x + 10 {
        for i12 in g.world.gen_town_y..g.world.gen_town_y + 10 {
            g.world.gen_cells[i11 as usize][i12 as usize] = 14;
        }
    }
}

/// `a.k:()V` — the TEMPLATE stitcher: for each terrain family's template
/// columns (col 0 = the town template, gated on the family matching the town
/// terrain), pick a random preloaded template, find an anchor whose footprint
/// is uniformly that family (the town column anchors at the town corner), blit
/// the template's tile words over `gen_tiles` (the -1 bytes transparent, the
/// blocked bit from the template's 0x8000), flatten the cells to 14, and append
/// its exit rows (re-based to the anchor) — a type-4/8 exit bumps the four
/// placement-capacity counters.
fn stitch_templates(g: &mut Game) {
    if g.world.template_grids.is_empty() || g.world.template_exits.is_empty() {
        g.canvas.placement_exits = Vec::new();
        return;
    }
    let hi = 0xFFFF0000u32 as i32;
    let mut i2 = 0i32;
    for i3 in 0..TEMPLATE_COUNTS.len() as i32 {
        for i4 in 0..TEMPLATE_COUNTS[i3 as usize].len() as i32 {
            let cnt = TEMPLATE_COUNTS[i3 as usize][i4 as usize];
            if i4 == 0 && (i3 ^ 1) != g.world.gen_town_terrain {
                i2 += cnt;
            } else if cnt != 0 {
                loop {
                    let ie = i2 + e(g, cnt);
                    if ie < 0 || ie >= g.world.template_grids.len() as i32 {
                        break;
                    }
                    let tpl = match g.world.template_grids[ie as usize].clone() {
                        Some(t) => t,
                        None => break, // retail NPEs; the preload always fills them
                    };
                    let length = tpl[0].len() as i32;
                    let length2 = tpl.len() as i32;
                    let gw = g.world.gen_cells[0].len() as i32;
                    let gh = g.world.gen_cells.len() as i32;
                    let mut ie2 = e(g, gw - length);
                    let mut ie3 = e(g, gh - length2);
                    let mut i5 = 0i32;
                    if i4 != 0 {
                        'outer: for _ in 0..gw - length {
                            for _ in 0..gh - length2 {
                                let mut z2 = true;
                                'scan: for i8 in 0..length {
                                    for i9 in 0..length2 {
                                        let c = cell_at(g, ie2 + i8, ie3 + i9);
                                        let fam = i3 ^ 1;
                                        if ((fam & 1) != 0 && c != fam)
                                            || ((fam & 1) == 0 && (c & -2) != fam)
                                        {
                                            z2 = false;
                                            break 'scan;
                                        }
                                    }
                                }
                                if z2 {
                                    g.world.gen_pick_scratch[i5 as usize] = ((ie2 as i16 as i32)
                                        & 0xFFFF)
                                        | ((ie3 as i16 as i32).wrapping_shl(16) & hi);
                                    i5 += 1;
                                    break 'outer;
                                }
                                ie3 = (ie3 + 1) % (gh - length2);
                            }
                            ie2 = (ie2 + 1) % (gw - length);
                        }
                    } else if g.world.gen_town_x != -1 && g.world.gen_town_y != -1 {
                        g.world.gen_pick_scratch[0] = ((g.world.gen_town_x as i16 as i32) & 0xFFFF)
                            | ((g.world.gen_town_y as i16 as i32).wrapping_shl(16) & hi);
                        i5 = 1;
                    }
                    if i5 == 0 {
                        break;
                    }
                    let ie4 = e(g, i5);
                    let pick = g.world.gen_pick_scratch[ie4 as usize];
                    let s2 = (pick & 0xFFFF) as i16 as i32;
                    let s3 = ((pick & hi) >> 16) as i16 as i32;
                    for i10 in 0..length {
                        for i11 in 0..length2 {
                            let i12 = (s2 + i10) as usize;
                            let i13 = (s3 + i11) as usize;
                            let t = tpl[i11 as usize][i10 as usize];
                            if (t & 32768) == 0 {
                                g.world.gen_tiles[i13][i12] &= !0x8000;
                            }
                            let mut z3 = false;
                            let mut i14 = (g.world.gen_tiles[i13][i12] & 0xFFFF) as i16 as i32;
                            let mut i15 = ((g.world.gen_tiles[i13][i12] & hi) >> 16) as i16 as i32;
                            if (t & 255) as i8 != -1 {
                                i14 = t & 65535;
                                z3 = true;
                            }
                            if ((t >> 16) & 255) as i8 != -1 {
                                i15 = t >> 16;
                                z3 = true;
                            }
                            if z3 {
                                g.world.gen_tiles[i13][i12] = ((i14 as i16 as i32) & 0xFFFF)
                                    | ((i15 as i16 as i32).wrapping_shl(16) & hi);
                                g.world.gen_tiles[i13][i12] |= i32::MIN;
                            }
                            g.world.gen_cells[i13][i12] = 14;
                        }
                    }
                    let exits = g.world.template_exits[ie as usize]
                        .clone()
                        .unwrap_or_default();
                    for row in exits.iter() {
                        if g.world.gen_exit_count as usize == g.world.gen_exit_rows.len() {
                            break;
                        }
                        let m = g.world.gen_exit_count as usize;
                        for (i17, v) in row.iter().enumerate() {
                            g.world.gen_exit_rows[m][i17] = *v;
                        }
                        g.world.gen_exit_rows[m][0] =
                            ((((row[0] & 0xFFFF) as i16 as i32 + s2) as i16 as i32) & 0xFFFF)
                                | (((((row[0] & hi) >> 16) as i16 as i32 + s3) as i16 as i32)
                                    .wrapping_shl(16)
                                    & hi);
                        let kind = (g.world.gen_exit_rows[m][8] & 255) as i8;
                        if kind == 4 || kind == 8 {
                            g.world.gen_cap_cat0 += 2;
                            g.world.gen_cap_cat1 += 2;
                            g.world.gen_cap_objects += 5;
                            g.world.gen_cap_cat2 += 2;
                        }
                        g.world.gen_exit_count += 1;
                    }
                    if i4 == 0 {
                        break;
                    }
                }
                i2 += cnt;
            }
        }
    }
    let m = g.world.gen_exit_count as usize;
    let mut exits = vec![vec![0i32; 11]; m];
    for (i18, row) in exits.iter_mut().enumerate() {
        row[..11].copy_from_slice(&g.world.gen_exit_rows[i18][..11]);
    }
    g.canvas.placement_exits = exits;
    g.world.gen_exit_rows = Vec::new(); // f82f = null
}

/// `a.m41a:(II)I` — the nearest walkable, un-blocked tile to `(x, y)` in a
/// growing 15-radius box scan, packed `(x | y << 16)`, or -1.
fn nearest_walkable(g: &Game, i2: i32, i3: i32) -> i32 {
    let h = g.world.gen_tiles.len() as i32;
    let w = g.world.gen_tiles[0].len() as i32;
    for i4 in 0..15 {
        for i5 in i3 - i4..=i3 + i4 {
            for i6 in i2 - i4..=i2 + i4 {
                if i6 >= 0
                    && i6 < w
                    && i5 >= 0
                    && i5 < h
                    && (g.world.gen_tiles[i5 as usize][i6 as usize] & 32768) != 0
                    && (g.world.gen_tiles[i5 as usize][i6 as usize] & i32::MIN) == 0
                {
                    return ((i6 as i16 as i32) & 0xFFFF)
                        | ((i5 as i16 as i32).wrapping_shl(16) & (0xFFFF0000u32 as i32));
                }
            }
        }
    }
    -1
}

/// `a.m42a:(I)I` — scatter up to `i2` DISTINCT walkable tiles into the pick
/// scratch (each temporarily un-walked to prevent duplicates, then restored),
/// shrinking the ask until every pick lands; the final set is marked BLOCKED.
/// Returns the placed count.
fn scatter_walkable(g: &mut Game, mut i2: i32) -> i32 {
    let hi = 0xFFFF0000u32 as i32;
    let d = g.world.gen_scatter_cursor;
    loop {
        let mut i3 = 0i32;
        while i3 < i2 {
            let x = e(g, ishr(g.world.gen_w, 1)).wrapping_add(ishr(g.world.gen_w, 2));
            let y = e(g, ishr(g.world.gen_h, 1)).wrapping_add(ishr(g.world.gen_h, 2));
            let pick = nearest_walkable(g, x, y);
            g.world.gen_pick_scratch[(d + i3) as usize] = pick;
            if pick == -1 {
                break;
            }
            let py = ((pick & hi) >> 16) as i16 as i32;
            let px = (pick & 0xFFFF) as i16 as i32;
            g.world.gen_tiles[py as usize][px as usize] &= !32768;
            i3 += 1;
        }
        for i4 in 0..i3 {
            let pick = g.world.gen_pick_scratch[(d + i4) as usize];
            let py = ((pick & hi) >> 16) as i16 as i32;
            let px = (pick & 0xFFFF) as i16 as i32;
            g.world.gen_tiles[py as usize][px as usize] |= 32768;
        }
        if i3 == i2 {
            break;
        }
        i2 -= 1;
    }
    for i5 in 0..i2 {
        let pick = g.world.gen_pick_scratch[(d + i5) as usize];
        let py = ((pick & hi) >> 16) as i16 as i32;
        let px = (pick & 0xFFFF) as i16 as i32;
        g.world.gen_tiles[py as usize][px as usize] |= i32::MIN;
    }
    i2
}

/// `a.b:(Z)V` — the wilderness CREATURE spawn: size each party kind's group
/// through [`scatter_walkable`], allocate `npc_entities`, and fill each row from
/// its def (position from the scatter pick, HP pair from def col 6, the -1
/// sentinels, the `m84c` carried-loot roll), bumping the capacity counters and
/// the live tally.
fn spawn_wilderness_creatures(g: &mut Game, _z2: bool) {
    if g.canvas.npc_defs.is_empty() {
        g.canvas.npc_entities = Vec::new();
        return;
    }
    let hi = 0xFFFF0000u32 as i32;
    g.world.gen_scatter_cursor = 0;
    for i2 in 0..g.world.party_kind_count {
        let sized = scatter_walkable(g, g.world.party_group_sizes[i2 as usize]);
        g.world.party_group_sizes[i2 as usize] = sized;
        g.world.gen_scatter_cursor += sized;
    }
    let d = g.world.gen_scatter_cursor;
    g.canvas.npc_entities = vec![vec![0i32; 32]; d as usize];
    g.world.gen_scatter_cursor = 0;
    for i3 in 0..g.world.party_kind_count {
        for _ in 0..g.world.party_group_sizes[i3 as usize] {
            let ie = e(g, g.world.party_candidate_counts[i3 as usize]);
            let i5 = g.world.party_candidates[i3 as usize][ie as usize];
            let i6 = g.world.gen_scatter_cursor as usize;
            let i8 = g.world.gen_pick_scratch[g.world.gen_scatter_cursor as usize];
            g.world.gen_scatter_cursor += 1;
            let hp = g.canvas.npc_defs[i5 as usize][6];
            {
                let row = &mut g.canvas.npc_entities[i6];
                row[0] = i8;
                row[1] = -1;
                row[2] = -1;
                row[3] = 0;
                row[4] = (((i8 & 0xFFFF) as i16 as i32) << 12) + 2048;
                row[5] = ((((i8 & hi) >> 16) as i16 as i32) << 12) + 2048;
                row[6] = 0;
                row[7] = 0;
                row[8] = 0;
                row[9] = 0;
                row[10] = 0;
                row[11] = i5;
                row[12] =
                    ((hp as i16 as i32) & 0xFFFF) | ((hp as i16 as i32).wrapping_shl(16) & hi);
                row[13] = 0;
                row[14] = -1;
                row[15] = -1;
                row[17] = -1;
                row[18] = -1;
                row[20] = -1;
                row[21] = -1;
                row[22] = -1;
                row[24] = -1;
            }
            let loot = crate::world::creature_init(g, i6); // c.m84c(i6)
            g.canvas.npc_entities[i6][19] = loot;
            g.world.gen_cap_cat0 += 2;
            g.world.gen_cap_cat1 += 2;
            g.world.gen_cap_objects += 4;
            g.world.gen_cap_cat2 += 2;
            g.world.tally_c += 1;
        }
    }
}

/// `a.c:(I)V` — pick the player SPAWN: the nearest walkable tile to the entry
/// edge (`i2` 0 north / 1 east / 2 south / 3 west / 4 the river crossing); on a
/// dead map, the first walkable cell, else flood the whole grid walkable and
/// spawn at the centre with no exits. The spawn is marked blocked and the
/// creature spawn (`b(Z)`) runs with the crossing flag.
fn pick_spawn(g: &mut Game, i2: i32) {
    let hi = 0xFFFF0000u32 as i32;
    let mut z2 = false;
    let pick = match i2 {
        0 => nearest_walkable(g, g.world.gen_north_x, g.world.gen_north_y + 2),
        1 => nearest_walkable(g, g.world.gen_east_x - 2, g.world.gen_east_y),
        2 => nearest_walkable(g, g.world.gen_south_x, g.world.gen_south_y - 2),
        4 => {
            z2 = true;
            nearest_walkable(g, g.world.gen_cross_x, g.world.gen_cross_y)
        }
        _ => nearest_walkable(g, g.world.gen_west_x + 2, g.world.gen_west_y),
    };
    if pick != -1 {
        g.world.gen_spawn_x = (pick & 0xFFFF) as i16 as i32;
        g.world.gen_spawn_y = ((pick & hi) >> 16) as i16 as i32;
    } else {
        let mut z3 = false;
        'outer: for i5 in 0..g.world.gen_tiles.len() {
            for i6 in 0..g.world.gen_tiles[0].len() {
                if (g.world.gen_tiles[i5][i6] & 32768) != 0
                    && (g.world.gen_tiles[i5][i6] & i32::MIN) == 0
                {
                    g.world.gen_spawn_x = i6 as i32;
                    g.world.gen_spawn_y = i5 as i32;
                    z3 = true;
                    break 'outer;
                }
            }
        }
        if !z3 {
            // The dead-map flood: every tile walkable, spawn at the centre, no exits.
            for row in g.world.gen_tiles.iter_mut() {
                for t in row.iter_mut() {
                    *t = -65536;
                    *t |= 32768;
                    *t &= i32::MAX;
                }
            }
            g.world.gen_spawn_x = (g.world.gen_tiles[0].len() >> 1) as i32;
            g.world.gen_spawn_y = (g.world.gen_tiles.len() >> 1) as i32;
            g.canvas.placement_exits = Vec::new();
        }
    }
    let (sx, sy) = (g.world.gen_spawn_x as usize, g.world.gen_spawn_y as usize);
    g.world.gen_tiles[sy][sx] |= i32::MIN;
    spawn_wilderness_creatures(g, z2); // b(z2)
}

/// `a.n:()V` — re-open the spawn and every creature tile as walkable (they were
/// blocked to keep the scatter distinct).
fn reopen_spawn_tiles(g: &mut Game) {
    let hi = 0xFFFF0000u32 as i32;
    let (sx, sy) = (g.world.gen_spawn_x as usize, g.world.gen_spawn_y as usize);
    g.world.gen_tiles[sy][sx] |= 32768;
    for i3 in 0..g.canvas.npc_entities.len() {
        let p0 = g.canvas.npc_entities[i3][0];
        let py = ((p0 & hi) >> 16) as i16 as i32;
        let px = (p0 & 0xFFFF) as i16 as i32;
        g.world.gen_tiles[py as usize][px as usize] |= 32768;
    }
}

/// `a.h:()V` — the EXIT/SHOP stocking pass over the stitched `placement_exits`:
/// a type-4 exit becomes a DOOR (the 0xFF marker, a random `random_door_mask`
/// facing, the running door id `tally_e` += 2, capped at 30); a surviving
/// type-4/8 exit (type 8 on a coin flip) stocks the four holder tables
/// (cat0/def_e, cat1/def_p, cat2/def_h, objects/def_r) with level-budgeted
/// random picks (`w[17]/5 + def_r[0][4]`, capped 2500) — the weapon/armor/helm
/// rows through [`crate::world::apply_placement_category_def`]-style init, the
/// object rows with the gold-pile pack; `tally_c` counts the live shops.
fn stock_exits(g: &mut Game) {
    let hi = 0xFFFF0000u32 as i32;
    g.world.departed_level = 0; // f95d = 0
    for i2 in 0..g.canvas.placement_exits.len() {
        let b2 = (g.canvas.placement_exits[i2][8] & 255) as i8;
        if b2 <= 0 {
            continue;
        }
        if g.world.tally_e >= 30 {
            g.canvas.placement_exits[i2][8] = 0;
            continue;
        }
        match b2 {
            4 => {
                let r = &mut g.canvas.placement_exits[i2];
                r[8] &= -16711681;
                r[8] |= 16711680;
                let ie = e(g, 6);
                let r = &mut g.canvas.placement_exits[i2];
                r[8] &= 16777215;
                r[8] |= ((ie as i8 as i32) << 24) & (-16777216i32);
                let mask = crate::world::random_door_mask(g, ie);
                let r = &mut g.canvas.placement_exits[i2];
                r[9] &= 65535;
                r[9] |= ((mask as i16 as i32) << 16) & hi;
                let e_id = g.world.tally_e;
                let r = &mut g.canvas.placement_exits[i2];
                r[8] &= -65281;
                r[8] |= ((e_id as i8 as i32) << 8) & 65280;
                g.world.tally_e += 2;
            }
            8 => {}
            _ => continue,
        }
        if b2 == 8 && e(g, 2) != 0 {
            g.canvas.placement_exits[i2][8] = 0;
            continue;
        }
        g.world.tally_c += 1;
        let mut i4 = gothic_jvm::java_div(g.canvas.player_state[17], 5)
            .unwrap()
            .wrapping_add(g.canvas.def_r[0][4]);
        if i4 > 2500 {
            i4 = 2500;
        }
        for i5 in 0..4 {
            // The four holder passes: (table, defs, gates, flags) per i5.
            let (i6, i7, i8, i9, i10, b3, b4, i12, z2, i11) = match i5 {
                0 => (10, 10, 12, 0, 2, 4, -1, 64, true, -1),
                1 => (10, 10, 12, 0, 2, 4, -1, 128, true, -1),
                2 => (10, 10, 12, 0, 2, 4, -1, 8192, true, -1),
                _ => (10, -1, -1, 1, 5, 4, 6, 256, false, 0),
            };
            for i13 in 0..i10 {
                if i13 >= i9 && e(g, i6) != 0 {
                    continue;
                }
                let mut z4 = if i7 != -1 { e(g, i7) == 0 } else { false };
                let z3 = if i8 != -1 && z4 { e(g, i8) == 0 } else { false };
                // The two def scans (the budgeted candidate counts, then the pick).
                let defs_len = gen_defs_len(g, i5);
                let mut i16 = 0i32;
                let mut i17 = 0i32;
                for i18 in 0..defs_len {
                    if gen_defs_at(g, i5, i18, b3 as usize) <= i4 {
                        if i7 == -1 || i8 == -1 {
                            i16 += 1;
                        } else if (gen_defs_at(g, i5, i18, 3) & 1) != 0 {
                            i17 += 1;
                        } else {
                            i16 += 1;
                        }
                    }
                }
                if i16 == 0 {
                    break;
                }
                let ie2 = e(g, i17);
                let ie3 = e(g, i16);
                let mut i14 = -1i32;
                let mut i15 = -1i32;
                let mut i19 = 0i32;
                let mut i20 = 0i32;
                for i21 in 0..defs_len {
                    if gen_defs_at(g, i5, i21, b3 as usize) <= i4 {
                        if i7 == -1 || i8 == -1 {
                            if ie3 == i20 {
                                i14 = i21 as i32;
                            }
                            i20 += 1;
                        } else if (gen_defs_at(g, i5, i21, 3) & 1) != 0 {
                            if ie2 == i19 {
                                i15 = i21 as i32;
                            }
                            i19 += 1;
                        } else {
                            if ie3 == i20 {
                                i14 = i21 as i32;
                            }
                            i20 += 1;
                        }
                    }
                }
                if z3 && i15 != -1 {
                    z4 = false;
                    i14 = i15;
                }
                let ia = gen_free_row(g, i5);
                let mut i22 = ia;
                if ia == -1 {
                    continue;
                }
                if i13 == 0 && i11 != -1 {
                    i14 = i11;
                }
                let exit0 = g.canvas.placement_exits[i2][0];
                {
                    let row = gen_table_row(g, i5, i22 as usize);
                    row[0] = exit0;
                    row[3] = i12;
                }
                if z2 {
                    // a(i14, z4, iArr10[i22]) — the category-def init + loot roll.
                    let mut row = gen_table_row(g, i5, i22 as usize).clone();
                    crate::world::apply_placement_category_def(g, i14, z4, &mut row);
                    *gen_table_row(g, i5, i22 as usize) = row;
                } else {
                    // The object (shop-pile) rows dedupe on (def, exit).
                    let mut i23 = -1i32;
                    for i24 in 0..g.canvas.placement_objects.len() {
                        if g.canvas.placement_objects[i24][4] == i14
                            && g.canvas.placement_objects[i24][0]
                                == g.canvas.placement_objects[i22 as usize][0]
                        {
                            i23 = i24 as i32;
                        }
                    }
                    if i23 >= 0 {
                        i22 = i23;
                    } else {
                        let row = gen_table_row(g, i5, i22 as usize);
                        row[4] = i14;
                        row[5] = 0;
                        row[b4 as usize] = 0;
                    }
                }
                if !z2 && i14 == 0 && b4 != -1 {
                    // The GOLD pile: the six-draw budgeted pack.
                    let i25 = gothic_jvm::java_div(i4, 20).unwrap();
                    let ie4 = ishr(e(g, i25), 2)
                        .wrapping_add(e(g, 2))
                        .wrapping_add(ishr(e(g, i25), 2))
                        .wrapping_add(e(g, 2))
                        .wrapping_add(ishr(e(g, i25), 2))
                        .wrapping_add(e(g, 2));
                    let i26 = ishr(i25, 2).wrapping_add(2);
                    let row = gen_table_row(g, i5, i22 as usize);
                    row[b4 as usize] = row[b4 as usize].wrapping_add(i26).wrapping_add(ie4);
                } else if b4 != -1 {
                    let bump = e(g, 8) + 1;
                    let row = gen_table_row(g, i5, i22 as usize);
                    row[b4 as usize] = row[b4 as usize].wrapping_add(bump);
                }
            }
        }
    }
}

/// The `h()` pass's per-slot def-table length (`iArr9`).
fn gen_defs_len(g: &Game, i5: i32) -> usize {
    match i5 {
        0 => g.canvas.def_e.len(),
        1 => g.canvas.def_p.len(),
        2 => g.canvas.def_h.len(),
        _ => g.canvas.def_r.len(),
    }
}

/// The `h()` pass's def read (`iArr9[i][k]`).
fn gen_defs_at(g: &Game, i5: i32, i: usize, k: usize) -> i32 {
    match i5 {
        0 => g.canvas.def_e[i][k],
        1 => g.canvas.def_p[i][k],
        2 => g.canvas.def_h[i][k],
        _ => g.canvas.def_r[i][k],
    }
}

/// The `h()` pass's holder-table free-row scan (`c.a(iArr10)`).
fn gen_free_row(g: &Game, i5: i32) -> i32 {
    match i5 {
        0 => crate::canvas::free_instance_row(&g.canvas.placement_category_0),
        1 => crate::canvas::free_instance_row(&g.canvas.placement_category_1),
        2 => crate::canvas::free_instance_row(&g.canvas.placement_category_2),
        _ => crate::canvas::free_instance_row(&g.canvas.placement_objects),
    }
}

/// The `h()` pass's holder-table row access (`iArr10[i]`).
fn gen_table_row(g: &mut Game, i5: i32, i: usize) -> &mut Vec<i32> {
    match i5 {
        0 => &mut g.canvas.placement_category_0[i],
        1 => &mut g.canvas.placement_category_1[i],
        2 => &mut g.canvas.placement_category_2[i],
        _ => &mut g.canvas.placement_objects[i],
    }
}

/// `a.m44b:(II)V` — the four BORDER travel triggers (type 8 over each edge
/// strip) and the single kind-41 return blob carrying the campaign return tile.
fn build_border_triggers(g: &mut Game, i2: i32, i3: i32) {
    let l = g.world.gen_w;
    let i = g.world.gen_h;
    let mut t = vec![vec![0i32; 7]; 4];
    t[0] = vec![8, 1, 0, l - 1, 0, 1, 0];
    t[1] = vec![8, 1, 0, l - 1, i - 2, i - 1, 0];
    t[2] = vec![8, 1, 0, 1, 0, i - 1, 0];
    t[3] = vec![8, 1, l - 2, l - 1, 0, i - 1, 0];
    g.canvas.trigger_table = t;
    g.canvas.placement_blobs = vec![vec![41, 0, 0, i2 as i8, i3 as i8]];
}

/// `a.a:(II)Z` — the template preload + world alloc: sum the template counts,
/// preload the `"d"` sections once ([`map_exists`]), verify every family's
/// templates share one shape, then allocate the generator grids and reset the
/// edge seeds/counters to the retail centre defaults.
fn ensure_templates_and_alloc(g: &mut Game, i2: i32, i3: i32) -> bool {
    // System.gc() — D7.
    let mut i4 = 0i32;
    for row in TEMPLATE_COUNTS.iter() {
        for c in row.iter() {
            i4 += *c;
        }
    }
    if g.world.template_grids.is_empty() || g.world.template_exits.is_empty() {
        g.world.template_grids = vec![None; i4 as usize];
        g.world.template_exits = vec![None; i4 as usize];
        if !map_exists(g, i4) {
            g.world.template_grids = Vec::new();
            g.world.template_exits = Vec::new();
            return false;
        }
    }
    let mut i7 = 0i32;
    for row in TEMPLATE_COUNTS.iter() {
        for c in row.iter() {
            if *c != 0 {
                let head = match &g.world.template_grids[i7 as usize] {
                    Some(t) => t,
                    None => return false,
                };
                let length = head[0].len();
                let length2 = head.len();
                for i10 in 0..*c {
                    match &g.world.template_grids[(i7 + i10) as usize] {
                        Some(t) => {
                            if t[0].len() != length || t.len() != length2 {
                                return false;
                            }
                        }
                        None => return false,
                    }
                }
                i7 += *c;
            }
        }
    }
    g.world.gen_cells = vec![vec![0i8; i2 as usize]; i3 as usize];
    g.world.gen_cells_swap = vec![vec![0i8; i2 as usize]; i3 as usize];
    g.world.gen_tiles = vec![vec![0i32; i2 as usize]; i3 as usize];
    g.world.gen_pick_scratch = vec![0i32; (i2 * i3) as usize];
    g.world.gen_cross_x = ishr(i2, 1);
    g.world.gen_cross_y = ishr(i3, 1);
    g.world.gen_north_x = ishr(i2, 1);
    g.world.gen_north_y = 0;
    g.world.gen_east_x = i2 - 1;
    g.world.gen_east_y = ishr(i3, 1);
    g.world.gen_south_x = ishr(i2, 1);
    g.world.gen_south_y = i3 - 1;
    g.world.gen_west_x = 0;
    g.world.gen_west_y = ishr(i3, 1);
    g.world.gen_exit_count = 0;
    g.world.gen_exit_rows = vec![vec![0i32; 11]; 100];
    g.world.gen_cap_cat0 = 0;
    g.world.gen_cap_cat1 = 0;
    g.world.gen_cap_objects = 0;
    g.world.gen_cap_cat2 = 0;
    true
}

/// `a.a:(I)Z` — `map_exists`: open the `"d"` pack, skip the campaign sections,
/// and preload every section ≥ 53 (the wilderness templates) — the raw grid via
/// `read_int_table`, the parsed placements via `read_placement_tables` with the
/// exits SAVED per template — running `unload_world` between parses and feeding
/// the loading bar. True once `i2` templates are in.
pub fn map_exists(g: &mut Game, i2: i32) -> bool {
    let mut z2 = false;
    let mut i3 = 0i32;
    let bytes = match g.shell.resources.get("d") {
        Some(b) => b.clone(),
        None => return false, // the null stream NPEs into the catch — false.
    };
    let mut dis = ByteSource::new(bytes);
    let r: Result<(), gothic_jvm::JavaError> = (|| {
        crate::world::read_pack_header(g, &mut dis)?; // o(dis)
        dis.read_short()?;
        let s2 = dis.read_short()? as i32;
        for i4 in 0..s2 {
            let s3 = dis.read_short()? as i32;
            if i4 >= 53 {
                g.world.template_grids[i3 as usize] =
                    Some(crate::world::read_int_table(g, &mut dis, false)?);
                crate::world::read_placement_tables(g, &mut dis)?; // b(dis)
                g.world.template_exits[i3 as usize] = Some(g.canvas.placement_exits.clone());
                crate::world::unload_world(g); // q()
                i3 += 1;
                g.level_load_task.progress_percent = gothic_jvm::java_div(15 * i3, i2).unwrap();
                if i3 == i2 {
                    z2 = true;
                    break;
                }
            } else {
                dis.skip(s3 as i64);
            }
        }
        Ok(())
    })();
    let _ = r; // catch (Exception): fall through with the partial state (close = no-op).
               // System.gc() — D7.
    z2
}

/// `a.a:(III)Z` (jadx `m45a`) — `try_load_map`: the full wilderness-map
/// generation. `i2` = the terrain kind (2 folds to 0 for the carve but keeps the
/// winter tile pack), `i3` = the variant, `i4` = the ENTRY edge. False (the
/// caller falls back to the campaign map 0) when the template preload fails.
pub fn try_load_map(g: &mut Game, i2in: i32, i3: i32, i4: i32, clock: &dyn Clock) -> bool {
    let mut i2 = i2in;
    let _ = crate::campaign_save::save_game(g, 3, clock); // c.m133e(3) — the autosave
    if g.canvas.player_state.is_empty() {
        return false; // if (c.w == null)
    }
    g.level_load_task.progress_percent = 0;
    if i2 == 2 {
        i2 = 0;
    }
    g.world.gen_terrain_kind = i2; // f89s = i2
    let s2 = (g.canvas.player_state[0] & 0xFFFF) as i16 as i32;
    let s3 = ((g.canvas.player_state[0] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
    crate::world::unload_world(g); // q()
    g.world.gen_w = 32;
    g.world.gen_h = 32;
    // The tile-page pick: winter (7) for the folded kind 2 (i2in == 2), else 0/3.
    if i2in == 2 {
        crate::sprite::load_sprite_frame_default(g, 7);
        g.world.level_origin = 458759;
    } else {
        crate::sprite::load_sprite_frame_default(g, 0);
        crate::sprite::load_sprite_frame_default(g, 3);
        g.world.level_origin = 196608;
    }
    let page = (g.world.level_origin & 0xFFFF) as i16 as i32;
    g.world.tile_w = gothic_jvm::java_div(
        g.canvas.sprite_meta[(page * 11) as usize] as i32,
        g.canvas.sprite_meta[(page * 11 + 5) as usize] as i32,
    )
    .unwrap();
    g.world.tile_h = gothic_jvm::java_div(
        g.canvas.sprite_meta[(page * 11 + 1) as usize] as i32,
        g.canvas.sprite_meta[(page * 11 + 6) as usize] as i32,
    )
    .unwrap();
    let (gw, gh) = (g.world.gen_w, g.world.gen_h);
    if !ensure_templates_and_alloc(g, gw, gh) {
        return false;
    }
    g.level_load_task.progress_percent = 15;
    // The retail re-picks the tile page after the alloc (verbatim re-run).
    if i2in == 2 {
        crate::sprite::load_sprite_frame_default(g, 7);
        g.world.level_origin = 458759;
    } else {
        crate::sprite::load_sprite_frame_default(g, 0);
        crate::sprite::load_sprite_frame_default(g, 3);
        g.world.level_origin = 196608;
    }
    carve_terrain(g, i4, i2, i3); // m43a(i4, i2, i3)
    bake_tiles(g); // c()
    g.level_load_task.progress_percent = 20;
    stamp_border(g); // j()
    stamp_town(g, i2); // d(i2)
    stitch_templates(g); // k()
    pick_spawn(g, i4); // c(i4)
    reopen_spawn_tiles(g); // n()
    g.world.dim0 = g.world.gen_w; // r = L
    g.world.dim1 = g.world.gen_h; // F = I
    g.canvas.player_state[11] = -1; // the WILDERNESS map id
    g.world.tile_map = g.world.gen_tiles.clone(); // b = f74e
    crate::world::reset_world_nav_caches(g); // a()
    g.canvas.tile_render = vec![0i32; (g.world.dim1 * 2 * g.world.dim0 * 2 * 3) as usize]; // c.S
    g.canvas.creature_aux = vec![Vec::new(); g.canvas.npc_entities.len()]; // c.f123b
    g.canvas.placement_category_0 = vec![vec![0i32; 9]; (g.world.gen_cap_cat0 + 15) as usize];
    g.canvas.placement_category_1 = vec![vec![0i32; 9]; (g.world.gen_cap_cat1 + 15) as usize];
    g.canvas.placement_objects = vec![vec![0i32; 7]; (g.world.gen_cap_objects + 15) as usize];
    g.canvas.placement_items = Vec::new(); // new int[0][0]
    g.canvas.placement_markers = Vec::new();
    g.canvas.placement_category_2 = vec![vec![0i32; 8]; (g.world.gen_cap_cat2 + 15) as usize];
    crate::world::clear_placement_table(&mut g.canvas.placement_category_0); // m55a(c.i)
    crate::world::clear_placement_table(&mut g.canvas.placement_category_1); // m55a(c.n)
    crate::world::clear_placement_table(&mut g.canvas.placement_objects); // m55a(c.l)
    crate::world::clear_placement_table(&mut g.canvas.placement_category_2); // m55a(c.y)
    stock_exits(g); // h()
    build_border_triggers(g, s2, s3); // m44b(s2, s3)
    g.level_load_task.progress_percent = 25;
    let (spx, spy) = (g.world.gen_spawn_x, g.world.gen_spawn_y);
    crate::world::build_level(g, spx, spy); // c(f81v, M)
    true
}
