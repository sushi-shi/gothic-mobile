//! Pixel gate for the ported D23/D38 MIRROR blits in `c.a` (`draw_sprite`).
//!
//! `draw_sprite_frame_t` blits one frame of an ASYMMETRIC reference atlas with
//! each mirror transform — 0 identity, 2 horizontal flip (D38), 1 vertical flip,
//! 3 both — and this test asserts the painted frame equals an INDEPENDENT in-test
//! mirror of the un-flipped (identity) blit, pixel-exact.
//!
//! Two things make the oracle independent of the code under test: the mirror
//! itself is a plain column/row reversal derived here (not from the port's
//! arithmetic), and each frame's location is found by scanning its target for
//! painted pixels — never by trusting the port's destination formula.
//!
//! Coverage / gap (named): this pins the mirror FAMILY of the `c.a` transform
//! switch — the source read order AND the per-orientation destination anchor
//! (transform 2 mirrors the placement about the anchor; 1/3 do not). It does NOT
//! cover the ROTATION transforms (4..7, which transpose the frame via an `s`/`s7`
//! swap) or the scale block (`i8|i9 != 0`); those remain a pinned boundary in
//! `draw_sprite` (omitted, not guessed). It also does not exercise the live
//! render path's frame-region loader — the atlas and region row are synthesized
//! here so the blit arithmetic is isolated.

use gothic_game_xlat::sprite::draw_sprite_frame_t;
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
    // `sprite_meta` left empty: the page-id guard reads `None`, never `-1`.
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

/// Read the painted frame into a `FRAME_W × FRAME_H` grid indexed `[col][row]`.
fn read_frame(img: &Image) -> Vec<Vec<u32>> {
    let (bx, by, bw, bh) = painted_bbox(img);
    assert_eq!(
        (bw, bh),
        (FRAME_W, FRAME_H),
        "painted frame is the wrong size"
    );
    (0..FRAME_W)
        .map(|c| {
            (0..FRAME_H)
                .map(|r| img.get(bx + c, by + r).unwrap())
                .collect()
        })
        .collect()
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
