//! `c` (GameCanvas) — the IN-WORLD PAINT: the state-6 frame renderer.
//!
//! `paint`'s first call (`c.f`, `render_frame`) clears the screen and, in the
//! in-world state (`game_state == 6`, Java `c.I == 6`), dispatches to one of two
//! world renderers: `render_world` (`c.d`, the depth-sorted entity render,
//! taken when the player column `w[11] != 0`) or `render_overworld` (`c.q`,
//! taken when `w[11] == 0`). Both begin with the shared tile-map background
//! `blit_tile_buffer` (`c.p`), which blits the offscreen tile cache the tile-cell
//! renderer `render_tiles_to_buffer` (`c.c`) paints, refreshed by `scroll_tile_cache`
//! (`c.E`).
//!
//! Implementation #1: strict transliteration (docs/TRANSLITERATION.md) — provably
//! the same program as the recovered Java, NOT idiomatic Rust; do not refactor.
//!
//! ## What this increment (19) paints and what is a boundary
//! - **Tile background (`c.p`/`c.E`/`c.c`):** ported. The visible tile grid is
//!   drawn into a mutable `gothic-me` Image cache from the tile map (`a.b`), the
//!   tile sprite base (`a.N`), and the sprite atlas (`f177a`/`f175b`), then blitted
//!   to the screen toroidally with the camera offset. Only the **identity tile
//!   orientation** (`b3 == 0`) is painted; the seven DirectGraphics flip/rotate
//!   orientations (`b3` 1–7) are **reference-gated** (R10/D23) — omitted, not
//!   guessed. The animated-tile page-column selector `a.f56b` is an unmodeled
//!   season/variant global, treated as its init `0` (D36 dormant-global pattern).
//! - **Player (`c.q`):** ported. The player is drawn at its projected world
//!   position as sprite `134`, the identity form of the world blit (`c.b`).
//! - **NPC entity render (`c.d`) and the sprite-animation table:** boundary
//!   (increment 20). The depth-sorted per-entity render `c.a([IZLGraphics)` selects
//!   a frame from the per-type sprite-descriptor tables (`f119w`/`f113e`/…), which
//!   are unmodeled; `w[11] == 0` keeps the live path on `c.q`, so this arm is not
//!   reached by the ported in-world frame.
//! - **HUD (`c.a(Graphics)`) and the overlay chrome (`c.b(Graphics,I)`/`c.i`/`c.l`
//!   /`c.u`):** collapsed no-ops (the D6/D28 subsystem-collapse pattern) — reached
//!   on the live path but unmodeled; nothing ported reads their output.

use gothic_jvm::{ishr, java_div, java_rem};

use gothic_me::graphics::{Graphics, TOP_LEFT};

use crate::game::Game;
use crate::sprite::{draw_sprite_frame_world, load_sprite_frame_default};
use crate::world::entity_point;

/// A world-paint arm that reaches a subsystem this increment does not model (the
/// loading-screen render, the `c.d` depth render, or the pause overlay). Panics
/// only if a frame that needs it is painted; the in-world state-6 path never
/// reaches one.
macro_rules! paint_boundary {
    ($name:literal) => {
        unimplemented!(concat!(
            "world-paint boundary: ",
            $name,
            " — reaches the loading / depth-render / overlay subsystem (a later increment)"
        ))
    };
}

/// `f175b[i*11 + k]` widened to `i32` (R8) — a sprite-meta short.
#[inline]
fn sm(g: &Game, i: i32, k: i32) -> i32 {
    g.canvas.sprite_meta[(i.wrapping_mul(11).wrapping_add(k)) as usize] as i32
}

/// `a.f56b` — the animated-tile page-column selector. An unmodeled
/// season/environment global (`a.java` static, init `0`, set only by the unported
/// environment setup); treated as its dormant init value (D36).
const A_F56B: i32 = 0;

/// `c.f:(Ljavax/microedition/lcdui/Graphics;)V` — `render_frame`. The first paint
/// call: clear to black, then render the current state. Increment 19 ports the
/// in-world arm (`game_state == 6`); the loading-screen arms (states 1/2/3) and the
/// paused pause-overlay (`c.n`) are recorded boundaries their own increments own.
/// Java's `synchronized (a.a)` world lock is a no-op under the single-threaded
/// serial model (R9).
pub fn render_frame(g: &mut Game, gfx: &mut Graphics) {
    if g.canvas.paused {
        // if (y) { c.n(graphics); return; }
        paint_boundary!("render_frame: pause overlay c.n(graphics)");
    }
    gfx.set_clip(0, 0, g.canvas.screen_width, g.canvas.screen_height);
    gfx.set_color(0);
    gfx.fill_rect(0, 0, g.canvas.screen_width, g.canvas.screen_height);
    match g.canvas.game_state {
        2 => paint_boundary!("render_frame case 2: loading render c.h(graphics)"),
        1 | 3 => paint_boundary!("render_frame case 1/3: load-progress render"),
        6 => {
            // synchronized (a.a) — the single-threaded serial model needs no lock.
            if g.canvas.player_state[11] != 0 {
                render_world(g, gfx); // c.d(graphics)
            } else {
                render_overworld(g, gfx); // c.q(graphics)
            }
        }
        _ => {} // Java: the switch has no default arm — falls through and returns.
    }
}

/// `c.d:(Ljavax/microedition/lcdui/Graphics;)V` — `render_world`, the
/// depth-sorted world render taken for a real gameplay map (`w[11]` = the map id
/// ≠ 0). Increment 19 ports its ENTRY GUARD and the shared base tile background
/// (`c.p`); the viewport-culled depth-sorted entity render and the interleaved
/// elevated-tile pass are a recorded boundary (increment 20). So a real map paints
/// its tile background here, faithfully, through the true `paint` entry.
///
/// The guard (jadx-exact): `((HG.f39l && HG.f40a > 17) || !HG.f39l) && !f221q &&
/// HG.v == 0` — draw the world unless a fullscreen menu (`hud_overlay_active` with
/// a menu id ≤ 17), the quick-menu (`quick_menu_open`), or a HUD state flag
/// (`menu_flags`) is up.
fn render_world(g: &mut Game, gfx: &mut Graphics) {
    if world_render_guard(g) {
        // c.p(graphics) — the shared base tile-layer background (ported).
        blit_tile_buffer(g, gfx);
        // [Viewport culling (n6..n13) → the depth-sorted entity render over the
        //  spatial grid `a.f59a` and `a.d` links (`c.a([IZLGraphics)`), interleaved
        //  with the elevated-tile pass (`c.a(IIILGraphics)`), draw the foreground
        //  entities and raised terrain ON TOP. They need the unmodeled per-type
        //  sprite-descriptor / animation tables (`f119w`/`f113e`/…): collapsed to a
        //  no-op here (the D6/D28 subsystem-collapse pattern), recorded for
        //  increment 20 — the background paints; the foreground entities do not yet.]
    }
    // The HUD tail (`c.o`/`c.e`/`c.c`/`c.u`/`c.b`/`c.l`): collapsed no-ops
    // (unmodeled; nothing ported reads their pixels).
    gfx.set_clip(0, 0, g.canvas.screen_width, g.canvas.screen_height);
}

/// `c.d`'s entry guard: `((HG.f39l && HG.f40a > 17) || !HG.f39l) && !f221q &&
/// HG.v == 0`. True when the world (not a fullscreen menu/overlay) should paint.
fn world_render_guard(g: &Game) -> bool {
    ((g.shell.hud_overlay_active && g.shell.current_menu_id > 17) || !g.shell.hud_overlay_active)
        && !g.canvas.quick_menu_open
        && g.shell.menu_flags == 0
}

/// `c.q:(Ljavax/microedition/lcdui/Graphics;)V` — `render_overworld`, the
/// in-world render taken when `w[11] == 0`. Draw the tile background (`c.p`),
/// project the player's reference point and draw it as sprite `134` (`c.b`), then
/// the HUD. The HUD (`c.a(Graphics)`) and its overlay chrome are collapsed no-ops
/// (unmodeled; the D6/D28 pattern), so nothing after the player is painted.
/// Numeric shape `[imul, ishr, imul, ishr]` (the player-point projection).
pub fn render_overworld(g: &mut Game, gfx: &mut Graphics) {
    blit_tile_buffer(g, gfx); // c.p(graphics)

    // a.c(w, m): the player's fixed-point reference point.
    let m = entity_point(&g.canvas.player_state);
    // int i2 = m[0] * a.i >> 12;  int i3 = m[1] * a.i >> 12;  (both axes use a.i — CFR-exact)
    let n = ishr(m[0].wrapping_mul(g.world.tile_w), 12);
    let n2 = ishr(m[1].wrapping_mul(g.world.tile_w), 12);
    // if (l(134)) b(i2, i3, 134, 0, 0, 0, graphics);
    if load_sprite_frame_default(g, 134) {
        draw_sprite_frame_world(g, gfx, n, n2, 134, 0, 0, 0);
    }
    hud_render(g, gfx); // c.a(graphics) — collapsed
                        // if (!HG.l) { if (h || r) { c.b(graphics,0); c.i(graphics); } if (t) c.l(graphics); }
                        // — the in-world HUD overlays; collapsed with c.a above.
    gfx.set_clip(0, 0, g.canvas.screen_width, g.canvas.screen_height);
}

/// `c.a:(Ljavax/microedition/lcdui/Graphics;)V` — the in-world HUD render (health
/// bar, radar, item bar, …). Collapsed to a documented no-op (the D6/D28
/// subsystem-collapse pattern): the HUD subsystem is unmodeled and no ported
/// observable reads its pixels. Restored with the HUD increment. Recorded here so
/// the frame paints the world and player.
fn hud_render(_g: &mut Game, _gfx: &mut Graphics) {}

/// `c.p:(Ljavax/microedition/lcdui/Graphics;)V` — `blit_tile_buffer`. Refresh the
/// offscreen tile cache (`c.E`), then blit it to the screen up to four times
/// (toroidally, so the wrapped cache covers the viewport) at the camera-derived
/// offset. Each blit is the identity `DirectGraphics.drawImage(f132a, x, y,
/// TOP|LEFT, 0)` under a clip that exposes the whole cache. Numeric shape
/// `[irem, imul, irem, imul, irem, iadd]` (the cache-origin and camera-fraction
/// offsets).
pub fn blit_tile_buffer(g: &mut Game, gfx: &mut Graphics) {
    scroll_tile_cache(g); // E()

    let tw = g.world.tile_w;
    let th = g.world.tile_h;
    let x_tiles = g.canvas.cache_cols; // X
    let y_tiles = g.canvas.cache_rows; // f134s (cache rows)

    // int i2 = ((-H) % X) * a.i;  int i3 = ((-af) % s) * a.p;
    let i2 = java_rem(g.canvas.cache_col_origin.wrapping_neg(), x_tiles)
        .unwrap()
        .wrapping_mul(tw);
    let i3 = java_rem(g.canvas.cache_row_origin.wrapping_neg(), y_tiles)
        .unwrap()
        .wrapping_mul(th);
    // int i4 = f166q >= 0 ? f166q % a.i : a.i + (f166q % a.i);
    let cam_x = g.canvas.camera_x;
    let cam_y = g.canvas.camera_y;
    let i4 = if cam_x >= 0 {
        java_rem(cam_x, tw).unwrap()
    } else {
        tw.wrapping_add(java_rem(cam_x, tw).unwrap())
    };
    let i5 = if cam_y >= 0 {
        java_rem(cam_y, th).unwrap()
    } else {
        th.wrapping_add(java_rem(cam_y, th).unwrap())
    };

    let (cache_w, cache_h) = match g.canvas.tile_buffer.as_ref() {
        Some(img) => (img.width(), img.height()),
        None => return, // f132a null (unallocated) — nothing to blit.
    };
    let base_x = i2.wrapping_sub(i4);
    let base_y = i3.wrapping_sub(i5);
    let span_x = x_tiles.wrapping_mul(tw); // X * a.i
    let span_y = y_tiles.wrapping_mul(th); // s * a.p

    // The four toroidal placements (each: clip to the cache rect, identity blit,
    // restore the clip). f132a is the cache Image.
    blit_cache(g, gfx, base_x, base_y, cache_w, cache_h);
    blit_cache(
        g,
        gfx,
        base_x.wrapping_add(span_x),
        base_y,
        cache_w,
        cache_h,
    );
    blit_cache(
        g,
        gfx,
        base_x,
        base_y.wrapping_add(span_y),
        cache_w,
        cache_h,
    );
    blit_cache(
        g,
        gfx,
        base_x.wrapping_add(span_x),
        base_y.wrapping_add(span_y),
        cache_w,
        cache_h,
    );
}

/// One `c.p` cache placement: save the clip, expose the cache rectangle at
/// `(x, y)`, `directGraphics.drawImage(f132a, x, y, TOP|LEFT, 0)`, restore the
/// clip. Manipulation `0` = identity (no flip/rotate), so a plain `draw_image`.
fn blit_cache(g: &Game, gfx: &mut Graphics, x: i32, y: i32, cache_w: i32, cache_h: i32) {
    let cache = match g.canvas.tile_buffer.as_ref() {
        Some(img) => img,
        None => return,
    };
    let (cx, cy, cw, ch) = (
        gfx.clip_x(),
        gfx.clip_y(),
        gfx.clip_width(),
        gfx.clip_height(),
    );
    gfx.clip_rect(x, y, cache_w, cache_h);
    gfx.draw_image(cache, x, y, TOP_LEFT);
    gfx.set_clip(cx, cy, cw, ch);
}

/// `c.E:()V` — `scroll_tile_cache`. Update the cache tile origin (`H`/`af`) from
/// the camera (floor-division: Java `/` truncates, the `< 0` decrement floors),
/// then repaint the newly-exposed tile columns/rows. A full-redraw request
/// (`f135a`) repaints the whole cache once. Numeric shape `[idiv, isub, idiv,
/// isub, iadd, iadd]`.
fn scroll_tile_cache(g: &mut Game) {
    let tw = g.world.tile_w;
    let th = g.world.tile_h;
    let cols = g.canvas.cache_cols; // X
    let rows = g.canvas.cache_rows; // s

    let mut i2 = g.canvas.cache_col_origin; // old H
    let mut i3 = g.canvas.cache_row_origin; // old af

    // H = f166q / a.i;  if (f166q < 0) H--;   (floor division)
    let mut new_h = java_div(g.canvas.camera_x, tw).unwrap();
    if g.canvas.camera_x < 0 {
        new_h = new_h.wrapping_sub(1);
    }
    // af = f167c / a.p;  if (f167c < 0) af--;
    let mut new_af = java_div(g.canvas.camera_y, th).unwrap();
    if g.canvas.camera_y < 0 {
        new_af = new_af.wrapping_sub(1);
    }
    g.canvas.cache_col_origin = new_h;
    g.canvas.cache_row_origin = new_af;

    if g.canvas.cache_dirty_full {
        // if (f135a) { c(H, af, H+X, af+s); f135a = false; return; }
        render_tiles_to_buffer(
            g,
            new_h,
            new_af,
            new_h.wrapping_add(cols),
            new_af.wrapping_add(rows),
        );
        g.canvas.cache_dirty_full = false;
        return;
    }

    // Incremental column refresh.
    if new_h != i2 {
        if i2 < new_h {
            while i2.wrapping_add(cols) < new_h {
                i2 = i2.wrapping_add(cols);
            }
            render_tiles_to_buffer(
                g,
                i2.wrapping_add(cols),
                i3,
                new_h.wrapping_add(cols),
                i3.wrapping_add(rows),
            );
        } else {
            while i2.wrapping_sub(cols) > new_h {
                i2 = i2.wrapping_sub(cols);
            }
            render_tiles_to_buffer(g, new_h, i3, i2, i3.wrapping_add(rows));
        }
        i2 = new_h;
    }
    // Incremental row refresh.
    if new_af != i3 {
        if i3 < new_af {
            while i3.wrapping_add(rows) < new_af {
                i3 = i3.wrapping_add(rows);
            }
            render_tiles_to_buffer(
                g,
                i2,
                i3.wrapping_add(rows),
                i2.wrapping_add(cols),
                new_af.wrapping_add(rows),
            );
        } else {
            while i3.wrapping_sub(rows) > new_af {
                i3 = i3.wrapping_sub(rows);
            }
            render_tiles_to_buffer(g, i2, new_af, i2.wrapping_add(cols), i3);
        }
    }
}

/// `c.c:(IIII)V` — `render_tiles_to_buffer`. Paint tile columns `[i2, i4)` × rows
/// `[i3, i5)` into the tile cache (`f132a`, via a transient Graphics that is the
/// observable of Java's retained `f133a = f132a.getGraphics()`): black the cell,
/// then for each layer (2 layers when `w[11] == 0`, else 1) blit the layer's tile
/// from the atlas page. Cache position wraps modulo the cache tile extents.
///
/// Only the identity orientation (`b3 == 0`) is painted; orientations 1–7 pass a
/// non-zero Nokia manipulation (flip/rotate) whose pixel semantics are
/// reference-gated (R10/D23) — omitted, not guessed. Numeric shape `[irem, imul,
/// irem, imul, ishr, iand, irem, imul, idiv, irem, imul]`.
fn render_tiles_to_buffer(g: &mut Game, i2: i32, i3: i32, i4: i32, i5: i32) {
    let tw = g.world.tile_w;
    let th = g.world.tile_h;
    let cols = g.canvas.cache_cols; // X
    let rows = g.canvas.cache_rows; // s
    let layers = if g.canvas.player_state[11] == 0 { 2 } else { 1 }; // w[11] == 0 ? 2 : 1

    // Map extents (a.b[0].length = dim0 columns, a.b.length = dim1 rows). Empty map
    // ⇒ no in-bounds cells (guarded per Java's a.b[row][col] indexing).
    let map_rows = g.world.tile_map.len() as i32; // a.b.length
    let map_cols = g
        .world
        .tile_map
        .first()
        .map(|r| r.len() as i32)
        .unwrap_or(0); // a.b[0].length

    // Take the cache out so a transient Graphics can borrow it while g stays
    // readable (Java aliases f132a/f133a; the observable is identical).
    let mut cache = match g.canvas.tile_buffer.take() {
        Some(img) => img,
        None => return,
    };
    {
        let mut cgfx = Graphics::new(&mut cache);
        let mut i6 = i2; // column
        while i6 < i4 {
            let mut i7 = i3; // row
            while i7 < i5 {
                let i8 = java_rem(i6, cols).unwrap().wrapping_mul(tw); // (i6 % X) * a.i
                let i9 = java_rem(i7, rows).unwrap().wrapping_mul(th); // (i7 % s) * a.p
                cgfx.set_color(0);
                cgfx.fill_rect(i8, i9, tw, th);
                if i6 >= 0 && i6 < map_cols && i7 >= 0 && i7 < map_rows {
                    // s2 starts at the layer-0 tile sprite base (a.N low word).
                    let mut s2 = (g.world.level_origin & 0xFFFF) as i16 as i32;
                    let cell = g.world.tile_map[i7 as usize][i6 as usize]; // a.b[row][col]
                    let mut i10 = 0;
                    while i10 < layers {
                        // b2 = (byte)((cell >> (i10<<4)) & 255);  (signed: >=0 ⇒ a tile)
                        let b2 = (ishr(cell, i10 << 4) & 0xFF) as i8 as i32;
                        // b3 = (byte)((cell >> (8 + (i10<<4))) & 15);  (orientation 0..7)
                        let b3 = (ishr(cell, 8 + (i10 << 4)) & 0x0F) as i8 as i32;
                        if b2 >= 0 {
                            let s3 = sm(g, s2, 5); // f175b[s2*11+5] — atlas columns
                            let s4 = sm(g, s2, 6); // f175b[s2*11+6] — atlas rows
                            let i11 = java_rem(b2, s3).unwrap().wrapping_mul(tw); // src x
                            let i12 = java_rem(java_div(b2, s3).unwrap(), s4)
                                .unwrap()
                                .wrapping_mul(th); // src y
                            let i13 = if sm(g, s2, 4) == 5 { A_F56B } else { 0 }; // page column
                            paint_tile_cell(g, &mut cgfx, s2, i13, i8, i9, i11, i12, b3, tw, th);
                        }
                        // s2 = layer-1 tile sprite base (a.N high word).
                        s2 = ((g.world.level_origin & (-65536)) >> 16) as i16 as i32;
                        i10 += 1;
                    }
                }
                i7 += 1;
            }
            i6 += 1;
        }
    }
    g.canvas.tile_buffer = Some(cache);
}

/// The per-cell atlas blit inside `c.c`. Draws sprite `s2`'s page image column
/// `i13` so its source sub-rectangle `(i11, i12, tw, th)` lands at cache cell
/// `(i8, i9)`. Only the identity orientation (`b3 == 0`) is painted; a non-zero
/// `b3` selects one of the seven Nokia flip/rotate manipulations, whose exact
/// pixel order is reference-gated (R10/D23) and omitted here (a recorded boundary),
/// not guessed. Numeric shape `[ineg, ineg, isub, isub]` (the identity offsets).
#[allow(clippy::too_many_arguments)]
fn paint_tile_cell(
    g: &Game,
    cgfx: &mut Graphics,
    s2: i32,
    i13: i32,
    i8: i32,
    i9: i32,
    i11: i32,
    i12: i32,
    b3: i32,
    tw: i32,
    th: i32,
) {
    if b3 != 0 {
        // Orientations 1..7: DirectGraphics FLIP_*/ROTATE_* manipulations
        // (8372/8192/180/16474/270/90/16654). Reference-gated (R10/D23): the source
        // row order / anchor handling is pinned against the reference before
        // implementation, never guessed. Omitted, not painted.
        return;
    }
    // f177a[s2][i13] — the decoded atlas page image (None ⇒ unloaded; Java would
    // NPE, the game guarantees it loaded before this runs; guarded, not painted).
    let page = match g
        .canvas
        .sprite_frames
        .get(s2 as usize)
        .and_then(|row| row.as_ref())
        .and_then(|row| row.get(i13 as usize))
        .and_then(|slot| slot.as_ref())
    {
        Some(img) => img,
        None => return,
    };
    // Identity: i15 = -i11; i16 = -i12; clipRect(i8, i9, a.i, a.p);
    // drawImage(page, i8 - i11, i9 - i12, TOP|LEFT, 0); restore clip.
    let (cx, cy, cw, ch) = (
        cgfx.clip_x(),
        cgfx.clip_y(),
        cgfx.clip_width(),
        cgfx.clip_height(),
    );
    cgfx.clip_rect(i8, i9, tw, th);
    cgfx.draw_image(page, i8.wrapping_sub(i11), i9.wrapping_sub(i12), TOP_LEFT);
    cgfx.set_clip(cx, cy, cw, ch);
}
