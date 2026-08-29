//! Pixel gate for the ported D23/D38 MIRROR and ROTATION blits in `c.a`
//! (`draw_sprite`) and the tile orientation blit (`render_tile`, D38).
//!
//! `draw_sprite_frame_t` blits one frame of an ASYMMETRIC reference atlas with
//! each transform — 0 identity, 2 horizontal flip, 1 vertical flip, 3 both, and
//! the four ROTATIONS 4 (16474) / 5 (270) / 6 (90) / 7 (16654), which transpose
//! the frame — and this test asserts the painted frame equals an INDEPENDENT
//! in-test reindex (mirror / transpose / rotate) of the un-transformed (identity)
//! blit, pixel-exact. `render_tile` (the elevated-tile path, D38) is driven
//! end-to-end over a synthetic one-cell world for ALL eight orientations, proving
//! the tile switch reaches the same primitives with the same result.
//!
//! Two things make the oracle independent of the code under test: the expected
//! grid is a plain column/row/axis reindex derived here (not from the port's
//! offset arithmetic), and each frame's location + SIZE is found by scanning its
//! target for painted pixels — never by trusting the port's destination formula
//! (so a rotation's swapped `frame_h × frame_w` bounding box is an independent
//! check that the transpose actually happened).
//!
//! Coverage / gap (named): this pins the mirror AND rotation families of the
//! `c.a` transform switch — the source read order, the per-orientation
//! destination anchor (transform 2 mirrors the placement about the anchor; 1/3 do
//! not), and the transpose + swapped clip of 4..7. It does NOT cover the
//! scale/shear block (`i8|i9 != 0`) — a facing-indexed per-line shear that no
//! ported call site reaches, left a documented boundary in `draw_sprite`. It also
//! does not exercise the live frame-region loader — the atlas/region rows are
//! synthesized here so the blit arithmetic is isolated.

use gothic_game_xlat::sprite::draw_sprite_frame_t;
use gothic_game_xlat::world_paint::render_tile;
use gothic_game_xlat::Game;
use gothic_me::graphics::Graphics;
use gothic_me::Image;

const IMG_W: i32 = 8;
const IMG_H: i32 = 6;
const SRC_X: i16 = 2;
const SRC_Y: i16 = 1;
const FRAME_W: i32 = 4;
const FRAME_H: i32 = 3;
const OFF_X: i16 = 1;
const OFF_Y: i16 = 1;
const PLACE_X: i32 = 30;
const PLACE_Y: i32 = 30;
const TARGET: i32 = 60;
/// Opaque red. The reference atlas encodes coordinates in G/B with a zero red
/// byte, so no atlas pixel ever collides with this background sentinel.
const SENTINEL: u32 = 0xFFFF_0000;

/// An asymmetric atlas: pixel `(ax, ay)` encodes its own coordinates, so every
/// pixel is distinct and any mirror visibly permutes them. Fully opaque.
fn reference_atlas() -> Image {
    let mut px = Vec::with_capacity((IMG_W * IMG_H) as usize);
    for ay in 0..IMG_H {
        for ax in 0..IMG_W {
            px.push(0xFF00_0000 | (((ax as u32) + 1) << 8) | ((ay as u32) + 1));
        }
    }
    Image::from_argb(IMG_W, IMG_H, px)
}

/// A game holding sprite 0 = the reference atlas with one 7-short region row.
fn game_with_sprite() -> Game {
    let mut g = Game::default();
    g.canvas.sprite_regions = vec![Some(vec![
        0,
        SRC_X,
        SRC_Y,
        FRAME_W as i16,
        FRAME_H as i16,
        OFF_X,
        OFF_Y,
    ])];
    g.canvas.sprite_frames = vec![Some(vec![Some(reference_atlas())])];
    // A real 11-short meta row (page id at [3] = 0, not -1): the faithful G-13
    // guard ladder treats an EMPTY meta table as Java's null `b` and paints
    // nothing, so the harness must model the initialized atlas state.
    g.canvas.sprite_meta = vec![0i16; 11];
    g
}

/// Blit sprite 0, frame 0, with `transform` into a fresh sentinel-filled target.
fn blit(transform: i32) -> Image {
    let g = game_with_sprite();
    let mut target = Image::create_mutable(TARGET, TARGET);
    target.pixels_mut().fill(SENTINEL);
    {
        let mut gfx = Graphics::new(&mut target);
        draw_sprite_frame_t(&g, &mut gfx, PLACE_X, PLACE_Y, 0, 0, 0, transform);
    }
    target
}

/// The bounding box of painted (non-sentinel) pixels — the frame's ACTUAL
/// destination rectangle, found without trusting the port's placement formula.
fn painted_bbox(img: &Image) -> (i32, i32, i32, i32) {
    let (mut minx, mut miny, mut maxx, mut maxy) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for y in 0..img.height() {
        for x in 0..img.width() {
            if img.get(x, y) != Some(SENTINEL) {
                minx = minx.min(x);
                miny = miny.min(y);
                maxx = maxx.max(x);
                maxy = maxy.max(y);
            }
        }
    }
    assert!(maxx >= minx, "nothing was painted");
    (minx, miny, maxx - minx + 1, maxy - miny + 1)
}

/// Read the painted frame into a `w × h` grid indexed `[col][row]`, asserting the
/// scanned bounding box is exactly `w × h` — so a rotation's SWAPPED extents are
/// an independent check (the transpose is not trusted, it is measured).
fn read_frame_dims(img: &Image, w: i32, h: i32) -> Vec<Vec<u32>> {
    let (bx, by, bw, bh) = painted_bbox(img);
    assert_eq!((bw, bh), (w, h), "painted frame is the wrong size");
    (0..w)
        .map(|c| (0..h).map(|r| img.get(bx + c, by + r).unwrap()).collect())
        .collect()
}

/// Read the painted frame into a `FRAME_W × FRAME_H` grid indexed `[col][row]`.
fn read_frame(img: &Image) -> Vec<Vec<u32>> {
    read_frame_dims(img, FRAME_W, FRAME_H)
}

fn at(grid: &[Vec<u32>], c: i32, r: i32) -> u32 {
    grid[c as usize][r as usize]
}

#[test]
fn mirror_blits_equal_an_independent_mirror_of_the_unflipped_blit() {
    let id = read_frame(&blit(0)); // the un-flipped (identity) reference

    // The frame must be asymmetric BOTH ways, or a mirror would be a no-op and the
    // gate vacuous.
    assert_ne!(
        at(&id, 0, 0),
        at(&id, FRAME_W - 1, 0),
        "reference atlas must be horizontally asymmetric"
    );
    assert_ne!(
        at(&id, 0, 0),
        at(&id, 0, FRAME_H - 1),
        "reference atlas must be vertically asymmetric"
    );

    // Transform 2 — horizontal flip (D38): columns reversed.
    let hf = read_frame(&blit(2));
    for c in 0..FRAME_W {
        for r in 0..FRAME_H {
            assert_eq!(
                at(&hf, c, r),
                at(&id, FRAME_W - 1 - c, r),
                "hflip[{c}][{r}] must equal identity[{}][{r}]",
                FRAME_W - 1 - c
            );
        }
    }

    // Transform 1 — vertical flip: rows reversed.
    let vf = read_frame(&blit(1));
    for c in 0..FRAME_W {
        for r in 0..FRAME_H {
            assert_eq!(
                at(&vf, c, r),
                at(&id, c, FRAME_H - 1 - r),
                "vflip[{c}][{r}] must equal identity[{c}][{}]",
                FRAME_H - 1 - r
            );
        }
    }

    // Transform 3 — both: columns and rows reversed.
    let bt = read_frame(&blit(3));
    for c in 0..FRAME_W {
        for r in 0..FRAME_H {
            assert_eq!(
                at(&bt, c, r),
                at(&id, FRAME_W - 1 - c, FRAME_H - 1 - r),
                "both[{c}][{r}] must equal identity[{}][{}]",
                FRAME_W - 1 - c,
                FRAME_H - 1 - r
            );
        }
    }
}

/// The independent expected grid for rotation `transform`, indexed `[i][j]` over
/// the SWAPPED extents (`i` in `0..FRAME_H`, `j` in `0..FRAME_W`), computed by
/// reindexing the identity frame `id[col][row]`. Derived here from the geometry
/// of each Nokia manipulation (NOT from the port's offset math):
///   4 (16474, transpose)     : id[j][i]
///   5 (270,   ROTATE_270)    : id[j][FRAME_H-1-i]
///   6 (90,    ROTATE_90)     : id[FRAME_W-1-j][i]
///   7 (16654, FLIP_V|ROT_270): id[FRAME_W-1-j][FRAME_H-1-i]
fn expected_rotation(id: &[Vec<u32>], transform: i32, i: i32, j: i32) -> u32 {
    match transform {
        4 => at(id, j, i),
        5 => at(id, j, FRAME_H - 1 - i),
        6 => at(id, FRAME_W - 1 - j, i),
        7 => at(id, FRAME_W - 1 - j, FRAME_H - 1 - i),
        _ => unreachable!("not a rotation transform"),
    }
}

/// The independent expected grid for a MIRROR transform (`c`/`r` over the
/// identity frame `id[col][row]`): 1 vertical (rows reversed), 2 horizontal
/// (columns reversed), 3 both.
fn expected_flip(id: &[Vec<u32>], transform: i32, c: i32, r: i32) -> u32 {
    match transform {
        1 => at(id, c, FRAME_H - 1 - r),
        2 => at(id, FRAME_W - 1 - c, r),
        3 => at(id, FRAME_W - 1 - c, FRAME_H - 1 - r),
        _ => unreachable!("not a mirror transform"),
    }
}

#[test]
fn rotation_blits_equal_an_independent_transpose_of_the_unrotated_blit() {
    let id = read_frame(&blit(0)); // the un-rotated (identity) reference

    // Asymmetric BOTH ways so every rotation visibly permutes the frame (else the
    // gate would be vacuous), AND FRAME_W != FRAME_H so the swapped bbox is a real
    // signal.
    assert_ne!(
        FRAME_W, FRAME_H,
        "frame must be non-square to expose a swap"
    );
    assert_ne!(at(&id, 0, 0), at(&id, FRAME_W - 1, 0));
    assert_ne!(at(&id, 0, 0), at(&id, 0, FRAME_H - 1));

    for transform in 4..=7 {
        // A rotation transposes: the scanned bbox must be FRAME_H × FRAME_W (this
        // measurement, not the port's formula, proves the transpose happened).
        let rot = read_frame_dims(&blit(transform), FRAME_H, FRAME_W);
        for i in 0..FRAME_H {
            for j in 0..FRAME_W {
                assert_eq!(
                    rot[i as usize][j as usize],
                    expected_rotation(&id, transform, i, j),
                    "rotation {transform} mismatch at [{i}][{j}]"
                );
            }
        }
    }

    // The four rotations must be pairwise DISTINCT permutations (a self-check that
    // no two cases collapsed to the same map).
    let grids: Vec<_> = (4..=7)
        .map(|t| read_frame_dims(&blit(t), FRAME_H, FRAME_W))
        .collect();
    for a in 0..grids.len() {
        for b in (a + 1)..grids.len() {
            assert_ne!(
                grids[a],
                grids[b],
                "rotations {} and {} produced identical output",
                a + 4,
                b + 4
            );
        }
    }
}

/// R3 (rotations): perturb one cell of the expected transpose and confirm the
/// comparator catches it — the rotation gate is live.
#[test]
fn red_proof_a_perturbed_cell_breaks_the_rotation_gate() {
    let id = read_frame(&blit(0));
    let rot = read_frame_dims(&blit(4), FRAME_H, FRAME_W); // pure transpose

    // The independent expectation (id[j][i]).
    let mut expected: Vec<Vec<u32>> = (0..FRAME_H)
        .map(|i| (0..FRAME_W).map(|j| at(&id, j, i)).collect())
        .collect();
    assert_eq!(
        rot, expected,
        "control: the real transpose matches id[j][i]"
    );

    expected[0][0] ^= 0x0000_00FF;
    assert_ne!(
        rot, expected,
        "red-proof: a perturbed expected cell must be caught by the rotation gate"
    );
}

/// R3: the pixel gate must be able to go RED. Confirm the real horizontal flip
/// matches the independent mirror, then perturb ONE column of the expected mirror
/// and confirm the comparison catches the mismatch — the gate is live, not
/// vacuous.
#[test]
fn red_proof_a_perturbed_column_breaks_the_mirror_gate() {
    let id = read_frame(&blit(0));
    let hf = read_frame(&blit(2));

    // The independent expectation the real gate compares against.
    let mut expected: Vec<Vec<u32>> = (0..FRAME_W)
        .map(|c| (0..FRAME_H).map(|r| at(&id, FRAME_W - 1 - c, r)).collect())
        .collect();

    // Unperturbed: the gate passes.
    assert_eq!(hf, expected, "control: the real hflip matches the mirror");

    // Perturb one column of the expected mirror — the comparison MUST now fail.
    for cell in expected[0].iter_mut() {
        *cell ^= 0x0000_00FF;
    }
    assert_ne!(
        hf, expected,
        "red-proof: a perturbed expected column must be caught by the gate"
    );
}

// ===========================================================================
// The elevated-tile path (`render_tile`, D38) — driven end-to-end so the tile
// orientation switch (`blit_tile_oriented`, a SEPARATE transliteration of the
// same eight-case switch) is gated, not just the sprite blit.
// ===========================================================================

/// Tile grid cell the test paints (kept clear of the map edge so the frame never
/// clips). `render_tile` indexes `tile_map[row][col]` directly (no bounds check),
/// so the map must contain it.
const TCOL: i32 = 6;
const TROW: i32 = 8;

/// A world holding sprite 0 = the 8×6 reference atlas as a 2×2 tile page
/// (`cols=rows=2`, so tile index 0 is the `4×3` sub-rect at atlas `(0, 0)`), and a
/// tile map whose cell `[TROW][TCOL]` is set per-call.
fn tile_game() -> Game {
    let mut g = Game::default();
    g.world.tile_w = FRAME_W; // a.i
    g.world.tile_h = FRAME_H; // a.p
    g.world.level_origin = 0; // low word ⇒ tile sprite base s = 0
    g.canvas.camera_x = 0;
    g.canvas.camera_y = 0;
    // sprite 0 meta: [4]=0 (page-column selector != 5 ⇒ n4=0), [5]=cols=2, [6]=rows=2.
    let mut meta = vec![0i16; 11];
    meta[5] = 2;
    meta[6] = 2;
    g.canvas.sprite_meta = meta;
    g.canvas.sprite_frames = vec![Some(vec![Some(reference_atlas())])];
    // A map large enough to contain (TROW, TCOL); cells default to 0 (tile 0,
    // orientation 0) but only the one cell we render is drawn.
    g.world.tile_map = vec![vec![0i32; (TCOL + 2) as usize]; (TROW + 2) as usize];
    g
}

/// Render tile `(TCOL, TROW)` at layer 0 with orientation `orient` (the cell's
/// bits 8–11) into a fresh sentinel-filled target.
fn tile_blit(orient: i32) -> Image {
    let mut g = tile_game();
    // layer 0: by = bits 0–7 = 0 (tile index 0); by2 = bits 8–11 = orient.
    g.world.tile_map[TROW as usize][TCOL as usize] = orient << 8;
    let mut target = Image::create_mutable(TARGET, TARGET);
    target.pixels_mut().fill(SENTINEL);
    {
        let mut gfx = Graphics::new(&mut target);
        render_tile(&g, &mut gfx, TCOL, TROW, 0);
    }
    target
}

#[test]
fn tile_orientations_match_independent_reindexes_of_the_identity_tile() {
    // The identity tile (atlas 4×3 sub-rect at (0,0)); asymmetric both ways.
    let tid = read_frame(&tile_blit(0));
    assert_ne!(at(&tid, 0, 0), at(&tid, FRAME_W - 1, 0));
    assert_ne!(at(&tid, 0, 0), at(&tid, 0, FRAME_H - 1));

    // Mirror family (1/2/3): same extents, reindexed columns/rows.
    for transform in 1..=3 {
        let g = read_frame(&tile_blit(transform));
        for c in 0..FRAME_W {
            for r in 0..FRAME_H {
                assert_eq!(
                    at(&g, c, r),
                    expected_flip(&tid, transform, c, r),
                    "tile mirror {transform} mismatch at [{c}][{r}]"
                );
            }
        }
    }

    // Rotation family (4..7): swapped extents (independently measured), transposed.
    for transform in 4..=7 {
        let g = read_frame_dims(&tile_blit(transform), FRAME_H, FRAME_W);
        for i in 0..FRAME_H {
            for j in 0..FRAME_W {
                assert_eq!(
                    g[i as usize][j as usize],
                    expected_rotation(&tid, transform, i, j),
                    "tile rotation {transform} mismatch at [{i}][{j}]"
                );
            }
        }
    }
}

/// R3 (tile path): the real transposed tile matches the independent transpose;
/// perturb one expected cell and confirm the gate catches it.
#[test]
fn red_proof_a_perturbed_cell_breaks_the_tile_rotation_gate() {
    let tid = read_frame(&tile_blit(0));
    let rot = read_frame_dims(&tile_blit(4), FRAME_H, FRAME_W);
    let mut expected: Vec<Vec<u32>> = (0..FRAME_H)
        .map(|i| (0..FRAME_W).map(|j| at(&tid, j, i)).collect())
        .collect();
    assert_eq!(
        rot, expected,
        "control: the real tile transpose matches id[j][i]"
    );
    expected[0][0] ^= 0x0000_00FF;
    assert_ne!(
        rot, expected,
        "red-proof: a perturbed expected cell must break the tile rotation gate"
    );
}

// --- CROSSWALK REGRESSIONS (findings G-13/G-14, docs/CROSSWALK_FINDINGS.md) -----

/// G-14: the Java transform tableswitch has NO returning default — an unknown
/// transform falls to the draw tail with zero offsets and manipulation 0, so
/// retail paints the ATLAS'S TOP-LEFT CORNER through the frame-sized clip at the
/// common destination. The port previously painted nothing.
#[test]
fn unknown_transform_paints_the_atlas_corner_like_retail() {
    let img = blit(9); // outside 0..7
    let (bx, by, bw, bh) = painted_bbox(&img);
    assert_eq!(
        (bx, by),
        (PLACE_X + OFF_X as i32, PLACE_Y + OFF_Y as i32),
        "the default paints at the common destination (x+off, y+off)"
    );
    assert_eq!((bw, bh), (FRAME_W, FRAME_H), "clipped to the frame extent");
    // With zero source offset the clip window shows atlas pixels (0,0)..(w,h):
    // the coordinate-encoding atlas puts (ax+1, ay+1) in G/B.
    for c in 0..FRAME_W {
        for r in 0..FRAME_H {
            let px = img.get(bx + c, by + r).unwrap();
            assert_eq!(
                px,
                0xFF00_0000 | (((c as u32) + 1) << 8) | ((r as u32) + 1),
                "atlas corner pixel ({c},{r})"
            );
        }
    }
}

/// G-13: the guard ladder reads `sprite_meta[sprite*11+3]` BEFORE the bounds
/// check — an out-of-range sprite id is retail's uncaught AIOOBE, a crash, not
/// a silent no-op.
#[test]
#[should_panic]
fn out_of_range_sprite_id_crashes_like_retail() {
    let g = game_with_sprite(); // meta holds exactly one 11-short row
    let mut target = Image::create_mutable(TARGET, TARGET);
    target.pixels_mut().fill(SENTINEL);
    let mut gfx = Graphics::new(&mut target);
    // Sprite 5: 5*11+3 = 58, far past the one meta row -> the faithful panic.
    draw_sprite_frame_t(&g, &mut gfx, PLACE_X, PLACE_Y, 5, 0, 0, 0);
}

/// G-13 companion: the PRE-INIT state (all tables empty = Java null) still
/// paints nothing and does not crash — the first two guards return.
#[test]
fn uninitialized_atlas_paints_nothing() {
    let g = Game::default();
    let mut target = Image::create_mutable(TARGET, TARGET);
    target.pixels_mut().fill(SENTINEL);
    {
        let mut gfx = Graphics::new(&mut target);
        draw_sprite_frame_t(&g, &mut gfx, PLACE_X, PLACE_Y, 0, 0, 0, 0);
    }
    for y in 0..TARGET {
        for x in 0..TARGET {
            assert_eq!(target.get(x, y), Some(SENTINEL));
        }
    }
}
