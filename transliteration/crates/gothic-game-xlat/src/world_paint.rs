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
//! ## Paint coverage
//! - **Tile background (`c.p`/`c.E`/`c.c`):** ported. The visible tile grid is
//!   drawn into a mutable `gothic-me` Image cache from the tile map (`a.b`), the
//!   tile sprite base (`a.N`), and the sprite atlas (`f177a`/`f175b`), then blitted
//!   to the screen toroidally with the camera offset. All eight DirectGraphics
//!   tile orientations (`b3` 0–7: identity + the flip/rotate manipulations) are
//!   painted through the shared [`blit_tile_oriented`] (the rotation half retires
//!   the D38 boundary). The animated-tile page-column selector `a.f56b` remains its
//!   retail default `0`; no retail bytecode writes the field after class init.
//! - **Foreground SPRITE entities (`c.d` visible block + `c.a([IZ)`):** ported
//!   (increment 20). `render_world` walks the `a.f59a` spatial grid, threads the
//!   visible entities into two depth-sorted lists (the `c.b`/`c.d` z-sort), and
//!   draws them in depth order via `render_entity` (`c.a([IZ)`), which selects a
//!   frame from the per-type sprite-descriptor caches (`f119w`/`f113e`/…, the ported
//!   `def_*`) and blits it through `draw_sprite_frame_world`. Interleaved with the
//!   elevated-tile pass `render_tile` (`c.a(III)`). The per-entity animation stepper
//!   `c.g` (`m99g`) advances a creature's frame. A creature's facing (`col7`)
//!   selects a blit transform that is reference-gated inside the blit (R10/D23).
//! - **MODEL-path entities (`c.d([I,Graphics)`):** ported. The player (`0x10`)
//!   and creatures/NPCs (`0x20`) render through the composed M3G/Mascot character
//!   renderer [`crate::model::render_model`].
//! - **Player (`c.q`):** ported. On the `w[11] == 0` path the player is drawn at its
//!   projected world position as sprite `134`, the identity form of the world blit.
//! - **HUD (`c.a(Graphics)`) and overlay chrome (`c.b(Graphics,I)`/`c.i`/`c.l`
//!   /`c.u`):** ported, including status bars, portraits, target/quickslot plates,
//!   dialogue choices, and message boxes.

use gothic_jvm::{ishr, java_div, java_rem};

use gothic_me::graphics::{Graphics, TOP_LEFT};

use crate::canvas::{menu_header_height, set_scroll_region_bounds};
use crate::game::{EntityRef, Game};
use crate::sprite::{
    draw_sprite_frame, draw_sprite_frame_sheared, draw_sprite_frame_t, draw_sprite_frame_world,
    load_sprite_frame_default,
};
use crate::world::{
    entity_depth_key, entity_descriptor, entity_point, entity_project, entity_row, entity_row_mut,
    iabs,
};

/// The high 16 bits of an `int` (`0xFFFF0000`) — the mask the world reuses for the
/// packed `lo | hi<<16` fields (`a.d[n][1]`'s z-sort link, the level-origin words).
const MASK_HI: i32 = 0xFFFF0000u32 as i32;

// The paint_boundary! macro retired batch 9 — every paint/text boundary is ported.

/// `f175b[i*11 + k]` widened to `i32` (R8) — a sprite-meta short.
#[inline]
fn sm(g: &Game, i: i32, k: i32) -> i32 {
    g.canvas.sprite_meta[(i.wrapping_mul(11).wrapping_add(k)) as usize] as i32
}

/// `c.h:(Ljavax/microedition/lcdui/Graphics;)V` — `render_splash` (batch 9): the
/// per-slide wash color `F[27 + slide_index - 1]` (retail catches a bad index and
/// falls back to white), the full-screen fill, and the centred splash image when
/// one is loaded (anchor 3 = HCENTER | VCENTER).
fn render_splash(g: &mut Game, gfx: &mut Graphics) {
    let idx = 27i32.wrapping_add(g.canvas.slide_index).wrapping_sub(1);
    let color = match g.canvas.color_palette.get(idx.max(0) as usize) {
        Some(c) if idx >= 0 => *c,
        _ => 0xFFFFFF, // catch (Exception) — the white fallback
    };
    gfx.set_color(color);
    gfx.fill_rect(0, 0, g.canvas.screen_width, g.canvas.screen_height);
    if let Some(img) = g.canvas.splash_image.clone() {
        // drawImage(b, aC / 2, l / 2, 3)
        gfx.draw_image(
            &img,
            g.canvas.screen_width / 2,
            g.canvas.screen_height / 2,
            3,
        );
    }
}

/// `c.f:(Ljavax/microedition/lcdui/Graphics;)V` — `render_frame`. The first paint
/// call: when paused, paint the pause overlay ([`paint_pause_overlay`], `c.n`) and
/// return; otherwise clear to black and render the current state. Increment 19 ports
/// the in-world arm (`game_state == 6`); batch 9 lands the loading arms: state 2
/// paints the splash ([`render_splash`]), states 1/3 the boot slide/progress render
/// (a missing slide on state 1 falls back to the splash; state 3 without one paints
/// nothing past the black clear, as retail). Java's
/// `synchronized (load_task.load_lock)` monitor is a no-op under the single-threaded
/// serial model (R9).
pub fn render_frame(g: &mut Game, gfx: &mut Graphics) {
    if g.canvas.paused {
        paint_pause_overlay(g, gfx); // if (y) { c.n(graphics); return; }
        return;
    }
    gfx.set_clip(0, 0, g.canvas.screen_width, g.canvas.screen_height);
    gfx.set_color(0);
    gfx.fill_rect(0, 0, g.canvas.screen_width, g.canvas.screen_height);
    match g.canvas.game_state {
        2 => render_splash(g, gfx), // c.h(graphics)
        1 | 3 => {
            // if (f103a == null) { if (I == 1) h(graphics); return; } — no load
            // task yet: state 1 shows the splash, state 3 just the black clear.
            if !g.canvas.load_task_constructed {
                if g.canvas.game_state == 1 {
                    render_splash(g, gfx);
                }
                return;
            }
            // The boot slide + progress render: the centred version string over
            // the splash (or the bare palette), then the progress bar.
            let i3 = ishr(g.canvas.screen_width, 1); // aC >> 1
            let b2 = ((ishr(g.canvas.font_metrics[1], 16) & 255) as i8) as i32;
            let mut i5 = g.level_load_task.progress_percent; // b.a
            if i5 > 100 {
                i5 = 100;
            }
            let font1 = g.canvas.fonts[1].expect("fonts[1] populated (HG.m2a / injected)");
            gfx.set_font(font1);
            gfx.set_clip(0, 0, g.canvas.screen_width, g.canvas.screen_height);
            let has_splash = g.canvas.splash_image.is_some();
            // try { F[27] / F[8] } catch { white } — the same guarded palette read.
            let pick = |g: &Game, k: usize| -> i32 {
                match g.canvas.color_palette.get(k) {
                    Some(c) => *c,
                    None => 0xFFFFFF,
                }
            };
            gfx.set_color(if has_splash { pick(g, 27) } else { pick(g, 8) });
            gfx.fill_rect(0, 0, g.canvas.screen_width, g.canvas.screen_height);
            let i2;
            if let Some(img) = g.canvas.splash_image.clone() {
                gfx.draw_image(
                    &img,
                    g.canvas.screen_width / 2,
                    g.canvas.screen_height / 2,
                    3,
                );
                gfx.set_color(g.canvas.color_palette[3]);
                i2 = g.canvas.screen_height.wrapping_sub(b2).wrapping_sub(20); // (l - b2) - 20 + 0
            } else {
                gfx.set_color(g.canvas.color_palette[5]);
                i2 = ishr(g.canvas.screen_height, 1); // l >> 1
            }
            // try { drawString(e, i3 + f[1] dx, (i2 - b2) + f[1] dy, 17) } catch {}
            let label = g.canvas.boot_version_text.clone().unwrap_or_default();
            let dx = ((g.canvas.font_metrics[1] & 255) as i8) as i32;
            let dy = ((ishr(g.canvas.font_metrics[1], 8) & 255) as i8) as i32;
            gfx.draw_string(
                &label,
                i3.wrapping_add(dx),
                i2.wrapping_sub(b2).wrapping_add(dy),
                17,
            ); // a null e throws in retail (caught); the Option default draws ""
            let i6 = i2.wrapping_add(5); // i2 += 5 (jadx mis-nests a break here — G-30 zone;
                                         // the bytecode falls through to the bar, always)
            let half = ishr(g.canvas.screen_width, 1);
            gfx.draw_rect(
                i3.wrapping_sub(gothic_jvm::java_div(half, 2).unwrap()),
                i6,
                half,
                10,
            );
            gfx.fill_rect(
                i3.wrapping_add(2)
                    .wrapping_sub(gothic_jvm::java_div(half, 2).unwrap()),
                i6.wrapping_add(2),
                gothic_jvm::java_div(half.wrapping_sub(3).wrapping_mul(i5), 100).unwrap(),
                7,
            );
        }
        6 => {
            // synchronized (load_task.load_lock) — the single-threaded serial model
            // needs no monitor around its one Game owner.
            if g.canvas.player_state[11] != 0 {
                render_world(g, gfx); // c.d(graphics)
            } else {
                render_overworld(g, gfx); // c.q(graphics)
            }
        }
        _ => {} // Java: the switch has no default arm — falls through and returns.
    }
}

/// `c.n:(Ljavax/microedition/lcdui/Graphics;)V` — `paint_pause_overlay`. The paused
/// screen `render_frame` shows in place of the world: a full-screen `F[3]` fill,
/// then the about/credits block (`boot_about_text`, jadx `f131g`) drawn centred +
/// word-wrapped into scroll region 3 (flags 44 = centre | vcentre | wrap), font 1.
/// The pen colour is `F[0]` (set before the region activation). Numeric shape `[]`
/// (pure control flow — every rect/region arg is a constant or a field). The about
/// text is empty until `boot_engine` builds it (its own boundary), so a pause before
/// that shows the fill with no text — faithful.
pub(crate) fn paint_pause_overlay(g: &mut Game, gfx: &mut Graphics) {
    gfx.set_clip(0, 0, g.canvas.screen_width, g.canvas.screen_height); // (0,0,aC,l)
    gfx.set_color(g.canvas.color_palette[3]); // F[3]
    gfx.fill_rect(0, 0, g.canvas.screen_width, g.canvas.screen_height);
    gfx.set_color(g.canvas.color_palette[0]); // F[0]
                                              // c(3, 0, 0, aC, l, 44) — activate region 3 over the whole screen.
    crate::canvas::set_scroll_region_bounds(
        g,
        3,
        0,
        0,
        g.canvas.screen_width,
        g.canvas.screen_height,
        44,
    );
    // a(f131g, 3, 1, graphics) — the about block, centred + word-wrapped in region 3.
    let about = g.canvas.boot_about_text.clone().unwrap_or_default();
    crate::text::draw_text_line(g, gfx, &about, 3, 1);
}

/// `c.paint:(Ljavax/microedition/lcdui/Graphics;)V` — the MIDlet canvas paint, the
/// owed-paint the run loop services each frame ([`crate::canvas::main_loop_tick`]).
/// Composes the two paint entries the way the device does: the world/state frame
/// [`render_frame`] (`c.f`, which clears the screen and, in-world, paints the tile
/// world + entities), then — when the HUD/menu overlay is up (`hud_overlay_active`,
/// `HG.l`) — the menu overlay [`crate::shell_paint::paint_menu`] (`HG.a`) on top, and
/// (when not paused) the quick-menu / message-box overlays. So one call paints the
/// main menu (state 5, a black frame under the menu) and the in-world HUD frame
/// (state 6, the world under any overlay) uniformly. The conversation and
/// message-box sub-paints (`c.u`/`c.l`) are composed here as in retail.
pub fn paint(g: &mut Game, gfx: &mut Graphics) {
    render_frame(g, gfx); // c.f(graphics)
    if g.shell.hud_overlay_active {
        // if (HG.l)
        crate::shell_paint::paint_menu(g, gfx); // HG.a(graphics)
        if !g.canvas.paused {
            // if (!y): `if (q) c.u; if (t) c.l;` (q = in_conversation, t = message box).
            if g.canvas.in_conversation {
                paint_conversation(g, gfx); // c.u(graphics)
            }
            if g.canvas.in_message_box {
                paint_message_box(g, gfx); // c.l(graphics)
            }
        }
    }
}

/// `c.g:(Ljavax/microedition/lcdui/Graphics;)V` — `paint_dialog_frame`. The
/// bevelled modal panel the message box (`c.l`) and the numeric prompt share: a
/// dark backing fill (`F[6]`), the header band (`F[8]`) and body well (`F[3]`)
/// inset fills, the two `F[5]` outline rects, and the decorative corner sprites
/// (`152`, one identity + one mirrored). When the panel captures a number
/// (`pause_key_armed`, jadx `f207A`) it also draws the up/down chevrons (`149`);
/// the two soft-key indicators (`135`) draw when their action id is set (`≠ 106`).
/// The mirrored corner (transform 2) now paints the ported horizontal-mirror blit
/// (D23); an unloaded decorative sprite stays dormant — [`draw_sprite_frame`]
/// no-ops it, so the panel fills + outlines always paint. Numeric shape (R8, `just numeric-shape
/// --show c.g:(Ljavax/microedition/lcdui/Graphics;)V`): the two `idiv` sprite-gap
/// divisions + the `>>16 & 255` `(byte)` glyph height + the inset offsets.
fn paint_dialog_frame(g: &mut Game, gfx: &mut Graphics) {
    let sm1486 = g.canvas.sprite_meta[1486] as i32;
    let i2 = sm1486.wrapping_add(5); // int i2 = f175b[1486] + 5;
                                     // int i3 = ((byte)((f[2] >> 16) & 255)) + 3;
    let i3 = (((ishr(g.canvas.font_metrics[2], 16) & 255) as i8) as i32).wrapping_add(3);
    let top = g.canvas.message_box_top; // f214j
    let h = g.canvas.message_box_height; // f213a
    let w = g.canvas.screen_width; // aC

    gfx.set_color(g.canvas.color_palette[6]); // F[6]
    gfx.fill_rect(0, top, w, h);
    gfx.set_color(g.canvas.color_palette[3]); // F[3]
    gfx.fill_rect(
        3,
        top.wrapping_add(i3).wrapping_add(2),
        w.wrapping_sub(6),
        h.wrapping_sub(i2.wrapping_add(i3)).wrapping_sub(2),
    );
    gfx.fill_rect(
        3,
        top.wrapping_add(h).wrapping_add(2).wrapping_sub(i2),
        w.wrapping_sub(6),
        i2.wrapping_sub(5),
    );
    gfx.set_color(g.canvas.color_palette[8]); // F[8]
    gfx.fill_rect(
        3,
        top.wrapping_add(3),
        w.wrapping_sub(6),
        i3.wrapping_sub(3),
    );
    gfx.set_color(g.canvas.color_palette[5]); // F[5]
    gfx.draw_rect(1, top.wrapping_add(1), w.wrapping_sub(3), h.wrapping_sub(3));
    gfx.draw_rect(
        1,
        top.wrapping_add(i3),
        w.wrapping_sub(3),
        h.wrapping_sub(i2.wrapping_add(i3)),
    );
    // a(1, f214j+1, 152, 0, g); a(aC-1, f214j+1, 152, 0, 0, 2, g) — the two corners
    // (the second mirrored, transform 2 → ported horizontal flip).
    draw_sprite_frame(g, gfx, 1, top.wrapping_add(1), 152, 0);
    draw_sprite_frame_t(g, gfx, w.wrapping_sub(1), top.wrapping_add(1), 152, 0, 0, 2);
    if g.canvas.pause_key_armed {
        // f207A: the numeric up/down chevrons (149) — the shop-quantity prompt.
        let gap = java_div(
            g.canvas.sprite_meta[1639] as i32,
            g.canvas.sprite_meta[1644] as i32,
        )
        .unwrap();
        let cy = top.wrapping_add(h).wrapping_sub(i2).wrapping_add(4);
        draw_sprite_frame(g, gfx, ishr(w, 1).wrapping_sub(gap), cy, 149, 0);
        draw_sprite_frame(g, gfx, ishr(w, 1), cy, 149, 1);
    }
    // int i4 = f175b[1485] / f175b[1490];
    let i4 = java_div(
        g.canvas.sprite_meta[1485] as i32,
        g.canvas.sprite_meta[1490] as i32,
    )
    .unwrap();
    if g.canvas.soft_key_left_action != 106 {
        draw_sprite_frame(
            g,
            gfx,
            4i32.wrapping_add(ishr(i4, 1)),
            top.wrapping_add(h).wrapping_sub(3),
            135,
            0,
        );
    }
    if g.canvas.soft_key_right_action != 106 {
        draw_sprite_frame(
            g,
            gfx,
            w.wrapping_sub(2).wrapping_sub(ishr(i4, 1)),
            top.wrapping_add(h).wrapping_sub(3),
            135,
            1,
        );
    }
}

/// `c.l:(Ljavax/microedition/lcdui/Graphics;)V` — `paint_message_box`. Paint the
/// modal box: full-screen clip, the [`paint_dialog_frame`] panel, the header line
/// (`message_box_header`, region 8, font 2), and — for a plain box
/// (`!pause_key_armed`) — the word-wrapped body (`message_box_body`, region 7,
/// font 2). The `pause_key_armed` (jadx `f207A`) numeric-prompt branch substitutes
/// the running quantity into the `@1` (price = `spinner_base_value * spinner_value`)
/// and `@x` (count = `spinner_value`) placeholder body lines before drawing, then
/// leaves the owner's body unchanged (Java mutates `f208c` in place and restores the
/// two rows). Ported inc-40-A. Numeric shape (R8): `[iadd, imul, iadd, iadd, iadd]`
/// — the two `substring` `iIndexOf + 1` offsets, the price `imul`, and the
/// `i2 + 1` / `i3 + 1` tail offsets.
fn paint_message_box(g: &mut Game, gfx: &mut Graphics) {
    gfx.set_clip(0, 0, g.canvas.screen_width, g.canvas.screen_height); // (0,0,aC,l)
    paint_dialog_frame(g, gfx); // g(graphics)
    let header = g.canvas.message_box_header.clone();
    crate::text::draw_text_line(g, gfx, &header, 8, 2); // a(f209h, 8, 2, graphics)
    if !g.canvas.pause_key_armed {
        let body = g.canvas.message_box_body.clone();
        crate::text::draw_text_lines(g, gfx, &body, 7, 2); // a(f208c, 7, 2, graphics)
        return;
    }
    // The f207A numeric-substitution branch: rewrite the `@1`/`@x` placeholder rows of
    // a transient copy of `f208c` with `f217W * f216O` (price) / `f216O` (count), draw
    // that, and leave the owner untouched (Java's in-place mutate-then-restore).
    let mut body = g.canvas.message_box_body.clone();
    if g.canvas.spinner_price_line >= 0 {
        // f218T line: substitute the total price f217W * f216O.
        let idx = g.canvas.spinner_price_line as usize;
        let base = g.canvas.spinner_base_value;
        let price = base.wrapping_mul(g.canvas.spinner_value);
        body[idx] = substitute_spinner_placeholder(&body[idx], "@1", price);
    }
    if g.canvas.spinner_count_line >= 0 {
        // ay line: substitute the count f216O.
        let idx = g.canvas.spinner_count_line as usize;
        let count = g.canvas.spinner_value;
        body[idx] = substitute_spinner_placeholder(&body[idx], "@x", count);
    }
    crate::text::draw_text_lines(g, gfx, &body, 7, 2); // a(f208c, 7, 2, graphics)
}

/// Substitute the numeric-spinner `value` into a body line at its `@1`/`@x` marker,
/// mirroring `paint_message_box` (`c.l`): the text before the marker
/// (`substring(0, indexOf(marker))`), the `value`, then the text after the run of
/// `@` padding — `substring(i2 + 1)` where `i2` is `lastIndexOf('@')`, or
/// `indexOf(marker) + 1` when the marker's own `@` is the last one. Every consumed
/// character (`@`, `1`, `x`) is ASCII, so the byte offsets `find`/`rfind` return are
/// char boundaries the slices split cleanly on.
fn substitute_spinner_placeholder(line: &str, marker: &str, value: i32) -> String {
    let idx = line
        .find(marker)
        .expect("the scanned placeholder line still contains its marker"); // indexOf(marker)
    let last_at = line
        .rfind('@')
        .expect("the scanned placeholder line still contains '@'"); // lastIndexOf('@')
    let i2 = if (last_at as i32) <= (idx as i32) {
        idx + 1 // iIndexOf + 1
    } else {
        last_at
    };
    format!("{}{}{}", &line[..idx], value, &line[i2 + 1..])
}

/// `c.d:(Ljavax/microedition/lcdui/Graphics;)V` — `render_world`, the
/// depth-sorted world render taken for a real gameplay map (`w[11]` = the map id
/// ≠ 0). Increment 20 ports its viewport cull, the shared base tile background
/// (`c.p`), the spatial-grid walk that threads the visible entities into two
/// depth-sorted lists (via the z-sort insert [`zsort_link`]), and the two render
/// passes: the depth-ordered per-entity render ([`render_entity`], `c.a([IZ)`)
/// interleaved with the elevated-tile pass ([`render_tile`], `c.a(III)`). So a real
/// gameplay map paints its foreground SPRITE entities (objects/items/markers/exit-class
/// rows) and raised terrain on top of the tiles, through the true `paint` entry.
///
/// MODEL-path entities — the player (`0x10`) and creatures/NPCs (`0x20`) — render
/// through the composed M3G/Mascot implementation in
/// [`crate::model::render_model`].
///
/// The guard (jadx-exact): `((HG.f39l && HG.f40a > 17) || !HG.f39l) && !f221q &&
/// HG.v == 0` — draw the world unless a fullscreen menu (`hud_overlay_active` with
/// a menu id ≤ 17), the quick-menu (`lockpick_open`), or a HUD state flag
/// (`menu_flags`) is up. Numeric shape `[idiv×4, iadd…, iand, ior, i2s, iinc×2,
/// ishr, i2s, imul, …]` (the cull divisions, the `(short)` link reads, the
/// `(n3+1)*4096` depth thresholds).
fn render_world(g: &mut Game, gfx: &mut Graphics) {
    if world_render_guard(g) {
        let tw = g.world.tile_w; // a.i
        let th = g.world.tile_h; // a.p
        let dim0 = g.world.dim0; // a.r
        let dim1 = g.world.dim1; // a.F

        // Viewport cull (Java `/` truncation): the on-screen tile window [n6,n8) ×
        // [n7,n9), clamped to the map, then widened to [n10,n12) × [n11,n13) with a
        // 6/7-tile margin (so a partly-off-screen entity/elevated tile still lists).
        let mut n6 = java_div(g.canvas.camera_x, tw).unwrap();
        let mut n7 = java_div(g.canvas.camera_y, th).unwrap();
        let mut n8 = java_div(g.canvas.screen_width, tw)
            .unwrap()
            .wrapping_add(2)
            .wrapping_add(n6);
        let mut n9 = java_div(g.canvas.screen_height, th)
            .unwrap()
            .wrapping_add(2)
            .wrapping_add(n7);
        if n6 < 0 {
            n6 = 0;
        }
        if n7 < 0 {
            n7 = 0;
        }
        if n8 > dim0 {
            n8 = dim0;
        }
        if n9 > dim1 {
            n9 = dim1;
        }
        let mut n10 = n6.wrapping_sub(6);
        let n11 = n7;
        let mut n12 = n8.wrapping_add(6);
        let mut n13 = n9.wrapping_add(7);
        if n10 < 0 {
            n10 = 0;
        }
        // n11 (== n7) is already clamped ≥ 0 above.
        if n12 > dim0 {
            n12 = dim0;
        }
        if n13 > dim1 {
            n13 = dim1;
        }

        gfx.set_clip(0, 0, g.canvas.screen_width, g.canvas.screen_height);
        // n14/n16: the main depth list head / last-inserted hint; n15/n17: the
        // elevated (0x1000 with col6 ≠ 0) depth list head / hint. -1 == empty.
        let mut n14 = -1i32;
        let mut n15 = -1i32;
        let mut n16 = -1i32;
        let mut n17 = -1i32;
        blit_tile_buffer(g, gfx); // c.p(graphics) — the base tile background.

        // Walk the visible spatial-grid cells; thread each occupant onto the main or
        // elevated depth list (its z-sort link lives in the high 16 bits of col 1).
        let mut n5 = n11;
        while n5 < n13 {
            let n4 = n16;
            let n3 = n17;
            let mut n2 = n10;
            while n2 < n12 {
                let mut n = g.world.entity_spatial_grid[n5 as usize][n2 as usize];
                while n != -1 {
                    // a.d[n][1] &= 0xFFFF; a.d[n][1] |= 0xFFFF0000  (reset the sort
                    // link to -1, keeping the spatial-grid next in the low half).
                    {
                        let er = g.world.entities[n as usize];
                        let r = entity_row_mut(g, er);
                        r[1] &= 0xFFFF;
                        r[1] |= MASK_HI;
                    }
                    let flags = entity_row(g, g.world.entities[n as usize])[3];
                    let mut bl = false;
                    // Java short-circuits: `col6` (`a.d[n][6]`) is read ONLY for a
                    // 0x1000 row — item/marker rows are `int[6]`, so evaluating col6
                    // for them would index out of bounds exactly as it would in Java.
                    if (flags & 0x1000) != 0 && entity_row(g, g.world.entities[n as usize])[6] != 0
                    {
                        if zsort_try_insert(g, n15, n, n3) {
                            n15 = n;
                        }
                        bl = true;
                        n17 = n;
                    }
                    if !bl {
                        if zsort_try_insert(g, n14, n, n4) {
                            n14 = n;
                        }
                        n16 = n;
                    }
                    // n = (short)(a.d[n][1] & 0xFFFF) — the spatial-grid next.
                    n = (entity_row(g, g.world.entities[n as usize])[1] & 0xFFFF) as i16 as i32;
                }
                n2 = n2.wrapping_add(1);
            }
            n5 = n5.wrapping_add(1);
        }

        // Pass 1 (behind): the main list's "under" layer — creatures draw their
        // 0x1000 shadow/behind sprite, other entities return early on `bl = true`.
        let mut n5 = n14;
        while n5 != -1 {
            render_entity(g, gfx, g.world.entities[n5 as usize], true);
            n5 = link_next(g, n5);
        }

        // Pass 2 (main + elevated tiles): draw the main list in depth order,
        // interleaving each grid row's elevated-tile column just after the entities
        // whose depth key falls within that row (`<= (n3+1)*4096`).
        let mut n4 = i32::MAX;
        let mut n5 = n14;
        if n5 != -1 {
            n4 = entity_depth_key(g, entity_row(g, g.world.entities[n5 as usize]));
        }
        let mut n3 = n11;
        while n3 < n13 {
            while n5 != -1 && n4 <= n3.wrapping_add(1).wrapping_mul(4096) {
                render_entity(g, gfx, g.world.entities[n5 as usize], false);
                let s = link_next(g, n5);
                n5 = s;
                if s == -1 {
                    n4 = i32::MAX;
                    continue;
                }
                n4 = entity_depth_key(g, entity_row(g, g.world.entities[n5 as usize]));
            }
            let mut n2 = n10;
            while n2 < n12 {
                // Walk the elevation chain: bits 12–14 = this cell's raise, bits
                // 28–30 = the next raised cell above, terminated by 7.
                let mut n = ishr(g.world.tile_map[n3 as usize][n2 as usize], 12) & 7;
                while n != 7 {
                    if n2 >= n6 && n3.wrapping_sub(n) >= n7 && n2 < n8 && n3.wrapping_sub(n) < n9 {
                        render_tile(g, gfx, n2, n3.wrapping_sub(n), 1);
                    }
                    n = ishr(
                        g.world.tile_map[(n3.wrapping_sub(n)) as usize][n2 as usize],
                        28,
                    ) & 7;
                }
                n2 = n2.wrapping_add(1);
            }
            n3 = n3.wrapping_add(1);
        }

        // The remaining main-list entities past the last grid row.
        while n5 != -1 {
            render_entity(g, gfx, g.world.entities[n5 as usize], false);
            n5 = link_next(g, n5);
        }

        // The elevated list: each row draws its behind pass then its main pass.
        let mut n5 = n15;
        while n5 != -1 {
            render_entity(g, gfx, g.world.entities[n5 as usize], true);
            render_entity(g, gfx, g.world.entities[n5 as usize], false);
            n5 = link_next(g, n5);
        }
    }
    // The HUD tail (jadx-exact): `if (!HG.f39l) { if (ae==-1) o(g); e(g); c(g);
    // if (q) u(g) else if (j) b(g); if (t) l(g); }` then setClip. (`q` =
    // in_conversation, `j` = lockpick_open, `t` = in_message_box.)
    if !g.shell.hud_overlay_active {
        if g.canvas.combat_target == -1 {
            hud_target_marker(g, gfx); // c.o(graphics)
        }
        hud_target_reticle(g, gfx); // c.e(graphics)
        paint_gameplay_hud(g, gfx); // c.c(graphics)
        if g.canvas.in_conversation {
            paint_conversation(g, gfx); // c.u(graphics)
        } else if g.canvas.lockpick_open {
            paint_lockpick_overlay(g, gfx); // c.b(graphics) (batch 6)
        }
        if g.canvas.in_message_box {
            paint_message_box(g, gfx); // c.l(graphics)
        }
    }
    gfx.set_clip(0, 0, g.canvas.screen_width, g.canvas.screen_height);
}

/// `c.t:(Graphics)V` — `paint_conversation_reading`. Paint the current dialogue line:
/// set the text region (9) view bounds, draw the word-wrapped `conversation_text`
/// there (font 2), then the "more text" continuation chevron (sprite 154, identity +
/// its transform-2 mirror). Shape (R8): the `by * len + 10` line advance.
fn paint_conversation_reading(g: &mut Game, gfx: &mut Graphics) {
    let (aj, au, r, z) = (
        g.canvas.conversation_region_x,
        g.canvas.conversation_region_y,
        g.canvas.conversation_region_w,
        g.canvas.conversation_region_h,
    );
    crate::canvas::set_scroll_region_view(g, 9, aj, au, r, z); // c.a(9, aj, au, r, z)
    let lines = g.canvas.conversation_text.clone();
    crate::text::draw_text_lines(g, gfx, &lines, 9, 2); // c.a(b, 9, 2, graphics)
    let by = ((ishr(g.canvas.font_metrics[2], 16) & 255) as i8) as i32;
    // int n = au + by * b.length + 10 + g[29];   (g[29] = font_offset_table[29])
    let n = au
        .wrapping_add(by.wrapping_mul(lines.len() as i32))
        .wrapping_add(10)
        .wrapping_add(g.canvas.font_offset_table[29] as i32);
    gfx.set_clip(aj, au, r, z.wrapping_sub(1));
    draw_sprite_frame(g, gfx, ishr(g.canvas.screen_width, 1), n, 154, 0);
    draw_sprite_frame_t(g, gfx, ishr(g.canvas.screen_width, 1), n, 154, 0, 0, 2);
}

/// `c.a:(Graphics,ILjava/lang/String;)V` — `paint_conversation_header`, the speaker
/// name bar: an `F[8]` fill + `F[6]`/`F[5]` bevel rects across the bottom, the two
/// corner sprites (152, one transform-2 mirrored → ported horizontal flip), then the name `string`
/// centred in scroll region 10 (font 2). Numeric shape (R8): the `b[1518]+b[1386]-1`
/// width, the `(b[1387]+b[1607]-n4) >> 1` vertical inset.
fn paint_conversation_header(g: &mut Game, gfx: &mut Graphics, _portrait: i32, string: &str) {
    let (ac, l) = (g.canvas.screen_width, g.canvas.screen_height);
    let by = ((ishr(g.canvas.font_metrics[2], 16) & 255) as i8) as i32;
    let n2 = (g.canvas.sprite_meta[1518] as i32)
        .wrapping_add(g.canvas.sprite_meta[1386] as i32)
        .wrapping_sub(1);
    let n3 = ac.wrapping_sub(n2).wrapping_sub(1);
    let n4 = by.wrapping_add(5).wrapping_add(5);
    // n5 = l - n4 - ((b[1387] + b[1607] - n4) >> 1);
    let inner = (g.canvas.sprite_meta[1387] as i32)
        .wrapping_add(g.canvas.sprite_meta[1607] as i32)
        .wrapping_sub(n4);
    let n5 = l.wrapping_sub(n4).wrapping_sub(ishr(inner, 1));
    gfx.set_color(g.canvas.color_palette[8]); // F[8]
    gfx.fill_rect(n2, n5, n3, n4);
    gfx.set_color(g.canvas.color_palette[6]); // F[6]
    gfx.draw_rect(
        n2,
        n5.wrapping_add(1),
        n3.wrapping_sub(1),
        n4.wrapping_sub(1),
    );
    gfx.set_color(g.canvas.color_palette[5]); // F[5]
    gfx.draw_rect(n2, n5, n3.wrapping_sub(1), n4.wrapping_sub(1));
    draw_sprite_frame(g, gfx, n2, n5, 152, 0);
    draw_sprite_frame_t(g, gfx, ac.wrapping_sub(1), n5, 152, 0, 0, 2);
    crate::canvas::set_scroll_region_bounds(
        g,
        10,
        n2.wrapping_add(4),
        n5.wrapping_add(4),
        n3.wrapping_sub(8),
        n4.wrapping_sub(8),
        156,
    );
    crate::text::draw_text_line(g, gfx, string, 10, 2); // c.a(string, 10, 2, graphics)
}

/// `c.s:(Graphics)V` — `paint_conversation_choices`, the selectable choice list. Walk
/// the choices ([`Game::conversation_choices`], each a word-wrapped `String[]` block —
/// D45), painting each block's bullet sprite (153) and its text lines (region 10, font
/// 2 via [`crate::text::draw_text_lines`]), advancing the running y by `by*lines + 10`.
/// The SELECTED block (`conversation_choice_index == i`, `az`) gets an `F[13]` highlight
/// bar behind it. A trailing continuation chevron (sprite 154, identity + its transform-2
/// mirror) closes the list. Uses the `conversation_scroll_i` (`i`) window offset the
/// choice-nav (`c.U`) maintains. Shape (R8): the `(by - b[1684]) >> 1 + 5` bullet-centre
/// y, the `by*len + 10` block advance.
fn paint_conversation_choices(g: &mut Game, gfx: &mut Graphics) {
    let (aj, au, r, z) = (
        g.canvas.conversation_region_x,
        g.canvas.conversation_region_y,
        g.canvas.conversation_region_w,
        g.canvas.conversation_region_h,
    );
    crate::canvas::set_scroll_region_view(g, 10, aj, au, r, z); // c.a(10, aj, au, r, z)
    let mut n = g.canvas.conversation_scroll_i; // int n = i (the scroll offset)
    let by = ((ishr(g.canvas.font_metrics[2], 16) & 255) as i8) as i32; // (byte)(f[2]>>16&0xFF)
    let n2 = (g.canvas.sprite_meta[1683] as i32).wrapping_add(16); // b[1683] + 16 (bullet inset)
                                                                   // n3 = ((by - b[1684]) >> 1) + 5   (Java `-` binds tighter than `>>`)
    let n3 = ishr(by.wrapping_sub(g.canvas.sprite_meta[1684] as i32), 1).wrapping_add(5);
    let choices = g.canvas.conversation_choices.clone(); // the String[] blocks (D45)
    for (i, block) in choices.iter().enumerate() {
        crate::canvas::set_scroll_region_bounds(
            g,
            10,
            aj.wrapping_add(n2),
            au.wrapping_add(n).wrapping_add(5),
            r.wrapping_sub(n2),
            z.wrapping_sub(n).wrapping_add(5),
            305,
        ); // c.c(10, aj+n2, au+n+5, r-n2, z-n+5, 305)
        let lines = block.len() as i32;
        gfx.set_clip(aj, au, r, z.wrapping_sub(1));
        if i as i32 == g.canvas.conversation_choice_index {
            gfx.set_color(g.canvas.color_palette[13]); // F[13] highlight
            gfx.fill_rect(
                aj,
                au.wrapping_add(n),
                r,
                by.wrapping_mul(lines).wrapping_add(10),
            );
            gfx.set_color(g.canvas.color_palette[5]); // F[5]
        }
        draw_sprite_frame(
            g,
            gfx,
            aj.wrapping_add(8),
            au.wrapping_add(n).wrapping_add(n3),
            153,
            0,
        );
        n = n.wrapping_add(by.wrapping_mul(lines).wrapping_add(10));
        crate::text::draw_text_lines(g, gfx, block, 10, 2); // c.a(stringArray, 10, 2, graphics)
    }
    gfx.set_clip(aj, au, r, z.wrapping_sub(1));
    let cx = ishr(g.canvas.screen_width, 1); // aC >> 1
    let cy = au.wrapping_add(n).wrapping_add(5);
    draw_sprite_frame(g, gfx, cx, cy, 154, 0); // c.a(aC>>1, au+n+5, 154, 0, graphics)
    draw_sprite_frame_t(g, gfx, cx, cy, 154, 0, 0, 2); // c.a(aC>>1, au+n+5, 154, 0, 0, 2, graphics)
}

/// `c.u:(Graphics)V` — `paint_conversation`, the scrolling-dialogue overlay. In the
/// reading mode (`!conversation_choice_mode`) it paints the wrapped dialogue line
/// ([`paint_conversation_reading`], `c.t`), the speaker name bar
/// ([`paint_conversation_header`], `c.a(G,int,String)` with the name
/// `localized_text(conversation_name_id)`), and the scroll indicators (sprites
/// 160/136/149). The choice-list mode (`conversation_choice_mode`, `B`) paints the
/// selectable choices (`c.s`). The decorative backdrop is the fully ported shared
/// [`paint_screen_chrome`] owner (`c.a(Graphics,ZZZI)`). Shape (R8): the `(n - s) >> 1`
/// chevron y and the two `idiv` sprite gaps. The complete caller and choice painter
/// are strict per-node crosswalks.
fn paint_conversation(g: &mut Game, gfx: &mut Graphics) {
    let (ac, l) = (g.canvas.screen_width, g.canvas.screen_height);
    gfx.set_clip(0, 0, ac, l);
    let mut bl = false;
    let mut bl2 = false;
    let portrait = if g.canvas.conversation_choice_mode {
        126
    } else {
        g.canvas.conversation_speaker
    };
    // c.a(graphics, false, false, false, portrait) — the shared screen chrome, ONE owner
    // (R4): the conversation backdrop and the inventory/character chrome are the same
    // `c.a:(Graphics,ZZZI)V`. bl=false → no gold panel; the text paints on top (below).
    paint_screen_chrome(g, gfx, false, false, false, portrait);
    let (aj, au, r, z) = (
        g.canvas.conversation_region_x,
        g.canvas.conversation_region_y,
        g.canvas.conversation_region_w,
        g.canvas.conversation_region_h,
    );
    gfx.set_clip(aj, au, r, z.wrapping_sub(1));
    gfx.set_color(g.canvas.color_palette[5]); // F[5]
    let n = java_div(
        g.canvas.sprite_meta[1639] as i32,
        g.canvas.sprite_meta[1644] as i32,
    )
    .unwrap(); // b[1639]/b[1644]
    let s = g.canvas.sprite_meta[1640] as i32; // b[1640]
    let mut n2 = au.wrapping_add(z).wrapping_add(3);
    if g.canvas.conversation_choice_mode {
        // B branch — the selectable choice list + its own header (portrait 126, the
        // fixed "choose" prompt string localized_text(174)) and scroll indicators.
        paint_conversation_choices(g, gfx); // c.s(graphics)
        if g.canvas.conversation_scroll_i > z.wrapping_sub(g.canvas.conversation_content_height) {
            bl = true; // i > z - G
        }
        if g.canvas.conversation_scroll_i < 0 {
            bl2 = true; // i < 0
        }
        gfx.set_clip(0, 0, ac, l);
        draw_sprite_frame(g, gfx, aj, n2, 160, 1); // c.a(aj, n2, 160, 1, graphics)
        draw_sprite_frame(
            g,
            gfx,
            ishr(g.canvas.sprite_meta[1606] as i32, 1),
            l,
            136,
            3,
        );
        let name = crate::shell_localization::localized_text(g, 174); // HG.a(174)
        paint_conversation_header(g, gfx, 126, &name); // c.a(graphics, 126, HG.a(174))
    } else {
        // non-B branch — the wrapped current line + the speaker name bar.
        paint_conversation_reading(g, gfx); // c.t(graphics)
        let by = ((ishr(g.canvas.font_metrics[2], 16) & 255) as i8) as i32;
        // int n3 = b.length * by + f[109];  (f[109] = scroll_region_table[9*11+10])
        let n3 = (g.canvas.conversation_text.len() as i32)
            .wrapping_mul(by)
            .wrapping_add(g.canvas.scroll_region_table[109] as i32);
        let s2 = g.canvas.font_offset_table[29] as i32; // g[29]
        if s2 > z.wrapping_sub(n3) {
            bl = true;
        }
        if s2 < 0 {
            bl2 = true;
        }
        gfx.set_clip(0, 0, ac, l);
        if !g.canvas.conversation_choices.is_empty() {
            draw_sprite_frame(g, gfx, aj.wrapping_add(r).wrapping_sub(s), n2, 160, 0);
        }
        draw_sprite_frame(
            g,
            gfx,
            ishr(g.canvas.sprite_meta[1606] as i32, 1),
            l,
            136,
            3,
        );
        let name = crate::shell_localization::localized_text(g, g.canvas.conversation_name_id);
        paint_conversation_header(g, gfx, g.canvas.conversation_speaker, &name);
        // c.a(graphics, an, HG.a(c.n))
    }
    gfx.set_clip(0, 0, ac, l);
    n2 = n2.wrapping_add(ishr(n.wrapping_sub(s), 1)); // n2 += (n - s) >> 1
    if bl2 {
        draw_sprite_frame(g, gfx, ishr(ac, 1).wrapping_sub(n), n2, 149, 0);
    }
    if bl {
        draw_sprite_frame(g, gfx, ishr(ac, 1), n2, 149, 1);
    }
}

/// Read the z-sort **next** link of entity `n` — the signed short in the high 16
/// bits of its `a.d[n][1]` (`(short)((col1 & 0xFFFF0000) >> 16)`, so `0xFFFF` reads
/// back as the `-1` end sentinel).
fn link_next(g: &Game, n: i32) -> i32 {
    ((entity_row(g, g.world.entities[n as usize])[1] & MASK_HI) >> 16) as i16 as i32
}

/// Set entity `n`'s z-sort next link (the high 16 bits of `a.d[n][1]`) to `val`,
/// narrowed to a signed short exactly as `(short)val << 16 & 0xFFFF0000` does.
fn link_set(g: &mut Game, n: i32, val: i32) {
    let er = g.world.entities[n as usize];
    let r = entity_row_mut(g, er);
    r[1] &= 0xFFFF;
    r[1] |= ((val as i16 as i32).wrapping_shl(16)) & MASK_HI;
}

/// `c.b:(III)Z` — the z-sort insert with a previous-node hint. If a hint `prev`
/// (`n3`) is given and `node` sorts at or after it, splice within the sublist from
/// `prev` (returns false — the list head is unchanged); otherwise insert from the
/// list head `head` (`n`) and return whether `node` became the new head. No numeric
/// ops of its own (`[]`) — pure list dispatch over [`zsort_link`].
fn zsort_try_insert(g: &mut Game, head: i32, node: i32, prev: i32) -> bool {
    if prev != -1 && !zsort_link(g, prev, node) {
        return false;
    }
    zsort_link(g, head, node)
}

/// `c.d:(II)Z` — link `node` (`n2`) into the depth list that starts at `head` (`n`),
/// ordered by [`entity_depth_key`] (`a.c`, ascending: the insert point is the first
/// node whose key is greater). Returns whether `node` became the new head. Rewrites
/// the high-16 next links via [`link_set`]. Numeric shape `[iand, ishr, i2s, iand,
/// i2s, ishl, iand, ior, …]` (the `(short)` link reads/writes).
fn zsort_link(g: &mut Game, head: i32, node: i32) -> bool {
    let node_key = entity_depth_key(g, entity_row(g, g.world.entities[node as usize]));
    let mut n3 = -1i32; // the node to insert after (-1 ⇒ at the head)
    let mut n4 = head;
    while n4 != -1 && node_key >= entity_depth_key(g, entity_row(g, g.world.entities[n4 as usize]))
    {
        n3 = n4;
        n4 = link_next(g, n4);
    }
    if n3 == -1 {
        // Insert at the head: node.next = old head.
        link_set(g, node, head);
        return true;
    }
    let s = link_next(g, n3); // the node currently after n3
    link_set(g, node, s); // node.next = s
    link_set(g, n3, node); // n3.next = node
    false
}

/// `c.a:([IZLjavax/microedition/lcdui/Graphics;)V` — `render_entity`. Draw one
/// entity's current animated sprite frame at its projected world position. The
/// per-type descriptor comes from the def cache the entity's category flag names
/// (`0x40` `def_e`, `0x80` `def_p`, `0x100` `def_r`, `0x2000` `def_h`, `0x400`
/// `def_u`, `0x1000` `def_w`, `0x200` `def_c`) — the same tables [`crate::world`]'s
/// `entity_descriptor` selects. `bl` selects the two-pass render: the "behind"
/// pass (`bl = true`) draws only a creature/exit-class row's (`0x1000`) shadow
/// sprite (`id - 8 + 185`) and returns for everything else; the main pass
/// (`bl = false`) draws the frame and, for `0x1000`, advances the animation via
/// [`anim_advance`] (`c.g`). Blits through [`draw_sprite_frame_world`] (`c.b`), so a
/// creature's facing `col7` MIRROR transform (1/2/3) is now painted by the ported
/// flip inside the blit (`draw_sprite`, D23); a rotation (4-7) stays gated (R10).
///
/// The MODEL-path entities — the player (`0x10`) and creatures/NPCs (`0x20`) — fall
/// through to `c.d([I,Graphics)` (the composed M3G/Mascot character), a documented
/// no-op boundary here. Numeric shape: the per-branch `[iand, i2s, ishr, iand, ishr,
/// i2s, isub]` anchor extracts, the `[imul, ishr, isub, imul, ishr]` projection, the
/// `[iadd, iadd]` placement, and the trailing `[iand×5]` overlay-flag tests.
pub fn render_entity(g: &mut Game, gfx: &mut Graphics, er: EntityRef, bl: bool) {
    let flags = entity_row(g, er)[3];
    // (nArray[3] & 0x100000): the hidden flag — never drawn.
    if (flags & 0x100000) != 0 {
        return;
    }
    let a_i = g.world.tile_w; // a.i

    // Select the sprite descriptor, the sprite anchor (s, n), the animation frame
    // (s2), and the blit transform (n2) from the flag-named def cache.
    let mut descriptor: Option<Vec<i32>> = None;
    let mut s = 0i32;
    let mut n = 0i32;
    let mut s2 = 0i32;
    let mut n2 = 0i32;
    if (flags & 0x40) != 0 {
        let col4 = entity_row(g, er)[4] as usize;
        descriptor = Some(g.canvas.def_e[col4].clone());
        let col5 = entity_row(g, er)[5];
        s = (col5 & 0xFFFF) as i16 as i32;
        n = (a_i >> 1).wrapping_sub(((col5 & MASK_HI) >> 16) as i16 as i32);
    } else if (flags & 0x80) != 0 {
        let col4 = entity_row(g, er)[4] as usize;
        descriptor = Some(g.canvas.def_p[col4].clone());
        let col5 = entity_row(g, er)[5];
        s = (col5 & 0xFFFF) as i16 as i32;
        n = (a_i >> 1).wrapping_sub(((col5 & MASK_HI) >> 16) as i16 as i32);
    } else if (flags & 0x100) != 0 {
        let col4 = entity_row(g, er)[4] as usize;
        descriptor = Some(g.canvas.def_r[col4].clone());
        let col5 = entity_row(g, er)[5];
        s = (col5 & 0xFFFF) as i16 as i32;
        n = (a_i >> 1).wrapping_sub(((col5 & MASK_HI) >> 16) as i16 as i32);
    } else if (flags & 0x2000) != 0 {
        let col4 = entity_row(g, er)[4] as usize;
        descriptor = Some(g.canvas.def_h[col4].clone());
        let col5 = entity_row(g, er)[5];
        s = (col5 & 0xFFFF) as i16 as i32;
        n = (a_i >> 1).wrapping_sub(((col5 & MASK_HI) >> 16) as i16 as i32);
    } else if (flags & 0x400) != 0 {
        let col4 = entity_row(g, er)[4] as usize;
        descriptor = Some(g.canvas.def_u[col4].clone());
        let col5 = entity_row(g, er)[5];
        s = (col5 & 0xFFFF) as i16 as i32;
        n = (a_i >> 1).wrapping_sub(((col5 & MASK_HI) >> 16) as i16 as i32);
        // s2 = (short)(y % b[1223]) — the shared time-driven marker frame (`c.y`).
        let period = g.canvas.sprite_meta[1223] as i32;
        s2 = (java_rem(g.canvas.frame_counter, period).unwrap()) as i16 as i32;
    } else if (flags & 0x1000) != 0 {
        let col4 = entity_row(g, er)[4] as usize;
        descriptor = Some(g.canvas.def_w[col4].clone());
        n2 = entity_row(g, er)[7];
        if !bl {
            s2 = (entity_row(g, er)[10] & 0xFFFF) as i16 as i32;
            anim_advance(g, er); // c.g(nArray) — advance to the next frame.
        }
    } else if (flags & 0x200) != 0 {
        let col4 = entity_row(g, er)[4] as usize;
        descriptor = Some(g.canvas.def_c[col4].clone());
        let col5 = entity_row(g, er)[5];
        s = (col5 & 0xFFFF) as i16 as i32;
        n = (a_i >> 1).wrapping_sub(((col5 & MASK_HI) >> 16) as i16 as i32);
    }

    if let Some(desc) = descriptor {
        // a.a(nArray, E): project to [x, y, z]; screen = x*a.i>>12, (y-z)*a.i>>12.
        let e = entity_project(entity_row(g, er));
        let n3 = ishr(e[0].wrapping_mul(a_i), 12);
        let n4 = ishr(e[1].wrapping_sub(e[2]).wrapping_mul(a_i), 12);
        let mut n5 = desc[1] & 0xFFFF;
        let s3 = ((desc[1] & MASK_HI) >> 16) as i16 as i32;
        if (flags & 0x80000) != 0 {
            n5 = 112;
        }
        if n5 != -1 {
            if bl {
                if (flags & 0x1000) != 0 {
                    // The creature/exit-class "behind" sprite (a shadow/underlay).
                    n5 = n5.wrapping_sub(8).wrapping_add(185);
                } else {
                    return;
                }
            }
            // if (!c.l(n5)) return; — lazily decode the frame's atlas page.
            if !load_sprite_frame_default(g, n5) {
                return;
            }
            draw_sprite_frame_world(
                g,
                gfx,
                n3.wrapping_add(s),
                n4.wrapping_add(n),
                n5,
                s3,
                s2,
                n2,
            );
        } else {
            // n5 == -1: the dev name-label path (setColor(0xFF0000); drawString(
            // HG.a(desc[0]), n3 - q, n4 - c, 20)). This development-only fallback is
            // unreachable for shipped sprite-bearing definitions; the reviewed
            // localization/font diagnostic draw is intentionally omitted.
        }
    }

    // c.d(nArray, graphics): the composed MODEL render for the player (0x10) and
    // creatures/NPCs (0x20), reached in the main pass as
    //   if (((flags & 0x10) != 0 || (flags & 0x20) != 0) && !bl) c.d(nArray, graphics);
    // (increment 21 — retires D39; the mirrored part orientation stays D23/D38).
    if ((flags & 0x10) != 0 || (flags & 0x20) != 0) && !bl {
        crate::model::render_model(g, gfx, er);
    }

    if (flags & 0x800) != 0 && !bl {
        // Java passes the aliased entity row. The painter is read-only; cloning
        // releases the immutable Game borrow before the mutable paint call.
        let row = entity_row(g, er).clone();
        paint_entity_blob(g, gfx, &row);
    }
    if (flags & 0x4000) != 0 && !bl {
        let row = entity_row(g, er).clone();
        paint_entity_effect(g, gfx, &row);
    }
    if (flags & 0x40000) != 0 && !bl {
        let row = entity_row(g, er).clone();
        paint_entity_overlay(g, gfx, &row);
    }
}

/// `c.e:([ILjavax/microedition/lcdui/Graphics;)V` — paint the three directed
/// flying-spell visuals. Retail's fall-through switch resolves definition names
/// 452/458/448 to sprites 173/180/181; phase two then shears the sprite from the
/// slot's current point toward its live target (or its stored endpoint).
fn paint_entity_effect(g: &mut Game, gfx: &mut Graphics, row: &[i32]) {
    let def = (row[6] & 0xFF) as i8 as i32;
    let name = g.canvas.def_u[def as usize][0];
    let slot = ((row[2] & MASK_HI) >> 16) as i16 as i32;
    let (sprite, sprite_frame, height): (i32, i32, i32) = match name {
        452 => (173, 0, 4096),
        458 => (180, 0, 4096),
        448 => (181, 0, 4096),
        _ => return,
    };
    if ((row[6] >> 16) & 0xFF) as i8 != 2 {
        return;
    }
    let target = match g.canvas.spell_targets[slot as usize] {
        Some(er) => entity_point(entity_row(g, er)),
        None => [row[9], row[10]],
    };
    let shear_x = target[0].wrapping_sub(row[4]);
    let shear_y = target[1].wrapping_sub(row[5]);
    let x = ishr(row[4].wrapping_mul(g.world.tile_w), 12).wrapping_sub(g.canvas.camera_x);
    let y = ishr(row[5].wrapping_mul(g.world.tile_w), 12)
        .wrapping_sub(g.canvas.camera_y)
        .wrapping_sub(ishr(height.wrapping_mul(g.world.tile_w), 12));
    if crate::sprite::load_sprite_frame(g, sprite, sprite_frame) {
        draw_sprite_frame_sheared(g, gfx, x, y, sprite, sprite_frame, 0, shear_x, shear_y);
    }
}

/// `c.l:([ILjavax/microedition/lcdui/Graphics;)V` — dispatch a live row from the
/// eight-slot `table_o` effect arena to its kind-specific painter.
fn paint_entity_overlay(g: &mut Game, gfx: &mut Graphics, row: &[i32]) {
    match row[11] {
        4 => paint_flash_effect(g, gfx, row),
        6 => paint_burst_effect(g, gfx, row),
        8 => paint_glow_effect(g, gfx, row),
        9 => paint_heal_effect(g, gfx, row),
        10 => paint_falling_effect(g, gfx, row),
        11 => paint_rising_effect(g, gfx, row),
        13 => paint_levelup_effect(g, gfx, row),
        14 => paint_ring_effect(g, gfx, row),
        _ => {}
    }
}

/// `c.k:([ILjavax/microedition/lcdui/Graphics;)V` — kind 14: sprite 184 at the
/// followed entity's projected height, rotated in four two-tick phases.
fn paint_ring_effect(g: &mut Game, gfx: &mut Graphics, row: &[i32]) {
    let x = ishr(row[4].wrapping_mul(g.world.tile_w), 12).wrapping_sub(g.canvas.camera_x);
    let y = ishr(row[5].wrapping_mul(g.world.tile_w), 12)
        .wrapping_sub(ishr(row[6].wrapping_mul(g.world.tile_w), 12))
        .wrapping_sub(g.canvas.camera_y);
    let transform = match ishr(g.canvas.frame_counter, 1) & 3 {
        0 => 0,
        1 => 5,
        2 => 3,
        _ => 6,
    };
    if load_sprite_frame_default(g, 184) {
        draw_sprite_frame_t(g, gfx, x, y, 184, 0, 0, transform);
    }
}

/// `c.j:([ILjavax/microedition/lcdui/Graphics;)V` — kind 4: the 15-tick
/// sprite-182 flash, with the current age as its frame.
fn paint_flash_effect(g: &mut Game, gfx: &mut Graphics, row: &[i32]) {
    let x = ishr(row[4].wrapping_mul(g.world.tile_w), 12).wrapping_sub(g.canvas.camera_x);
    let y = ishr(row[5].wrapping_mul(g.world.tile_w), 12)
        .wrapping_sub(ishr(row[6].wrapping_mul(g.world.tile_w), 12))
        .wrapping_sub(g.canvas.camera_y);
    let frame = 15i32.wrapping_sub(row[10]);
    if !load_sprite_frame_default(g, 182) || frame >= sm(g, 182, 2) {
        return;
    }
    draw_sprite_frame_t(g, gfx, x, y, 182, 0, frame, 0);
}

/// `c.g:([ILjavax/microedition/lcdui/Graphics;)V` — kind 6: the 24-tick
/// sprite-174 burst, with the current age as its frame.
fn paint_burst_effect(g: &mut Game, gfx: &mut Graphics, row: &[i32]) {
    let x = ishr(row[4].wrapping_mul(g.world.tile_w), 12).wrapping_sub(g.canvas.camera_x);
    let y = ishr(row[5].wrapping_mul(g.world.tile_w), 12)
        .wrapping_sub(ishr(row[6].wrapping_mul(g.world.tile_w), 12))
        .wrapping_sub(g.canvas.camera_y);
    let frame = 24i32.wrapping_sub(row[10]);
    if !load_sprite_frame_default(g, 174) || frame >= sm(g, 174, 2) {
        return;
    }
    draw_sprite_frame_t(g, gfx, x, y, 174, 0, frame, 0);
}

/// `c.b:([ILjavax/microedition/lcdui/Graphics;)V` — kind 8: the 16-tick
/// sprite-183 glow, with the current age as its frame.
fn paint_glow_effect(g: &mut Game, gfx: &mut Graphics, row: &[i32]) {
    let x = ishr(row[4].wrapping_mul(g.world.tile_w), 12).wrapping_sub(g.canvas.camera_x);
    let y = ishr(row[5].wrapping_mul(g.world.tile_w), 12)
        .wrapping_sub(ishr(row[6].wrapping_mul(g.world.tile_w), 12))
        .wrapping_sub(g.canvas.camera_y);
    let frame = 16i32.wrapping_sub(row[10]);
    if !load_sprite_frame_default(g, 183) || frame >= sm(g, 183, 2) {
        return;
    }
    draw_sprite_frame_t(g, gfx, x, y, 183, 0, frame, 0);
}

/// `c.h:([ILjavax/microedition/lcdui/Graphics;)V` — kind 9: ten teal-to-salmon
/// one-by-eight particle streaks rising around the followed entity.
fn paint_heal_effect(g: &Game, gfx: &mut Graphics, row: &[i32]) {
    let x = ishr(row[4].wrapping_mul(g.world.tile_w), 12).wrapping_sub(g.canvas.camera_x);
    let y = ishr(row[5].wrapping_mul(g.world.tile_w), 12)
        .wrapping_sub(ishr(row[6].wrapping_mul(g.world.tile_w), 12))
        .wrapping_sub(g.canvas.camera_y);
    let slot = ((row[2] & MASK_HI) >> 16) as i16 as i32;
    let particles = &g.canvas.effect_particles[slot as usize];
    let mut i = 0i32;
    while i < 60 {
        let z = particles[(i + 2) as usize] as i32;
        let weight = 8192i32.wrapping_sub(z).wrapping_mul(row[10]);
        let color = java_div(
            210i32
                .wrapping_mul(weight)
                .wrapping_add(113i32.wrapping_mul(196608i32.wrapping_sub(weight))),
            196608,
        )
        .unwrap()
        .wrapping_shl(16)
            | java_div(
                255i32
                    .wrapping_mul(weight)
                    .wrapping_add(141i32.wrapping_mul(196608i32.wrapping_sub(weight))),
                196608,
            )
            .unwrap()
            .wrapping_shl(8)
            | java_div(
                253i32
                    .wrapping_mul(weight)
                    .wrapping_add(140i32.wrapping_mul(196608i32.wrapping_sub(weight))),
                196608,
            )
            .unwrap();
        gfx.set_color(color);
        gfx.fill_rect(
            x.wrapping_add(ishr(
                (particles[i as usize] as i32).wrapping_mul(g.world.tile_w),
                12,
            )),
            y.wrapping_add(ishr(
                (particles[(i + 1) as usize] as i32).wrapping_mul(g.world.tile_w),
                12,
            ))
            .wrapping_sub(ishr(z.wrapping_mul(g.world.tile_w), 12)),
            1,
            8,
        );
        i = i.wrapping_add(6);
    }
}

/// `c.a:([ILjavax/microedition/lcdui/Graphics;)V` — kind 10: sprite 173 at the
/// falling point, sheared along the next `-2048` height step.
fn paint_falling_effect(g: &mut Game, gfx: &mut Graphics, row: &[i32]) {
    let scaled_z = ishr(row[6].wrapping_mul(g.world.tile_w), 12);
    let x = ishr(row[4].wrapping_mul(g.world.tile_w), 12)
        .wrapping_add(ishr(scaled_z, 1))
        .wrapping_sub(g.canvas.camera_x);
    let y = ishr(row[5].wrapping_mul(g.world.tile_w), 12)
        .wrapping_sub(scaled_z)
        .wrapping_sub(g.canvas.camera_y);
    if row[6] < 0 {
        return;
    }
    let step = ishr((-2048i32).wrapping_mul(g.world.tile_w), 12);
    let next_x = x.wrapping_add(ishr(step, 1));
    let next_y = y.wrapping_sub(step);
    if load_sprite_frame_default(g, 173) {
        draw_sprite_frame_sheared(
            g,
            gfx,
            x,
            y,
            173,
            0,
            0,
            next_x.wrapping_sub(x),
            next_y.wrapping_sub(y),
        );
    }
}

/// `c.f:([ILjavax/microedition/lcdui/Graphics;)V` — kind 11: sprite 178 at the
/// rising point plus its horizontal wobble.
fn paint_rising_effect(g: &mut Game, gfx: &mut Graphics, row: &[i32]) {
    let x = ishr(row[4].wrapping_mul(g.world.tile_w), 12)
        .wrapping_add(ishr(row[7].wrapping_mul(g.world.tile_w), 12))
        .wrapping_sub(g.canvas.camera_x);
    let y = ishr(row[5].wrapping_mul(g.world.tile_w), 12)
        .wrapping_sub(ishr(row[6].wrapping_mul(g.world.tile_w), 12))
        .wrapping_sub(g.canvas.camera_y);
    if load_sprite_frame_default(g, 178) {
        draw_sprite_frame(g, gfx, x, y, 178, 0);
    }
}

/// `c.i:([ILjavax/microedition/lcdui/Graphics;)V` — kind 13: ten yellow-to-gray
/// one-by-eight particle streaks rising around the followed entity.
fn paint_levelup_effect(g: &Game, gfx: &mut Graphics, row: &[i32]) {
    let x = ishr(row[4].wrapping_mul(g.world.tile_w), 12).wrapping_sub(g.canvas.camera_x);
    let y = ishr(row[5].wrapping_mul(g.world.tile_w), 12)
        .wrapping_sub(ishr(row[6].wrapping_mul(g.world.tile_w), 12))
        .wrapping_sub(g.canvas.camera_y);
    let slot = ((row[2] & MASK_HI) >> 16) as i16 as i32;
    let particles = &g.canvas.effect_particles[slot as usize];
    let mut i = 0i32;
    while i < 60 {
        let z = particles[(i + 2) as usize] as i32;
        let weight = 12288i32.wrapping_sub(z).wrapping_mul(row[10]);
        let color = java_div(
            255i32
                .wrapping_mul(weight)
                .wrapping_add(128i32.wrapping_mul(245760i32.wrapping_sub(weight))),
            245760,
        )
        .unwrap()
        .wrapping_shl(16)
            | java_div(
                255i32
                    .wrapping_mul(weight)
                    .wrapping_add(128i32.wrapping_mul(245760i32.wrapping_sub(weight))),
                245760,
            )
            .unwrap()
            .wrapping_shl(8)
            | java_div(
                0i32.wrapping_mul(weight)
                    .wrapping_add(0i32.wrapping_mul(245760i32.wrapping_sub(weight))),
                245760,
            )
            .unwrap();
        gfx.set_color(color);
        gfx.fill_rect(
            x.wrapping_add(ishr(
                (particles[i as usize] as i32).wrapping_mul(g.world.tile_w),
                12,
            )),
            y.wrapping_add(ishr(
                (particles[(i + 1) as usize] as i32).wrapping_mul(g.world.tile_w),
                12,
            ))
            .wrapping_sub(ishr(z.wrapping_mul(g.world.tile_w), 12)),
            1,
            8,
        );
        i = i.wrapping_add(6);
    }
}

/// `c.c:([ILjavax/microedition/lcdui/Graphics;)V` — dispatch the 0x800 entity
/// overlay from the low short of column 14. Style 0 is the tapered four-colour
/// line; style 1 is the two-colour doubled line. Other values paint nothing.
fn paint_entity_blob(g: &Game, gfx: &mut Graphics, row: &[i32]) {
    match (row[14] & 0xFFFF) as i16 {
        0 => paint_entity_tapered_line(g, gfx, row[4], row[5], row[6], row[7], row[8]),
        1 => paint_entity_double_line(g, gfx, row[4], row[5], row[6], row[7], row[8]),
        _ => {}
    }
}

/// `c.a:(IIIIILjavax/microedition/lcdui/Graphics;)V` — project two fixed-point
/// endpoints, draw their base and independently elevated top, then add the
/// palette-2/3 tapered segments at the ends.
fn paint_entity_tapered_line(
    g: &Game,
    gfx: &mut Graphics,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    packed_height: i32,
) {
    let tw = g.world.tile_w;
    let sx0 = ishr(x0.wrapping_mul(tw), 12).wrapping_sub(g.canvas.camera_x);
    let mut sy0 = ishr(y0.wrapping_mul(tw), 12).wrapping_sub(g.canvas.camera_y);
    let sx1 = ishr(x1.wrapping_mul(tw), 12).wrapping_sub(g.canvas.camera_x);
    let mut sy1 = ishr(y1.wrapping_mul(tw), 12).wrapping_sub(g.canvas.camera_y);
    gfx.set_color(g.canvas.color_palette[1]);
    gfx.draw_line(sx0, sy0, sx1, sy1);
    let h0 = (packed_height & 0xFFFF) as i16 as i32;
    let h1 = ((packed_height & MASK_HI) >> 16) as i16 as i32;
    sy0 = sy0.wrapping_sub(ishr(h0.wrapping_mul(tw), 12));
    sy1 = sy1.wrapping_sub(ishr(h1.wrapping_mul(tw), 12));
    gfx.set_color(g.canvas.color_palette[0]);
    gfx.draw_line(sx0, sy0, sx1, sy1);
    let x26 = java_div(sx0.wrapping_mul(26).wrapping_add(sx1.wrapping_mul(6)), 32).unwrap();
    let y26 = java_div(sy0.wrapping_mul(26).wrapping_add(sy1.wrapping_mul(6)), 32).unwrap();
    let x28 = java_div(sx0.wrapping_mul(28).wrapping_add(sx1.wrapping_mul(4)), 32).unwrap();
    let y28 = java_div(sy0.wrapping_mul(28).wrapping_add(sy1.wrapping_mul(4)), 32).unwrap();
    let x30 = java_div(sx0.wrapping_mul(30).wrapping_add(sx1.wrapping_mul(2)), 32).unwrap();
    let y30 = java_div(sy0.wrapping_mul(30).wrapping_add(sy1.wrapping_mul(2)), 32).unwrap();
    gfx.set_color(g.canvas.color_palette[2]);
    gfx.draw_line(
        java_div(sx0.wrapping_mul(2).wrapping_add(sx1.wrapping_mul(30)), 32).unwrap(),
        java_div(sy0.wrapping_mul(2).wrapping_add(sy1.wrapping_mul(30)), 32).unwrap(),
        sx1,
        sy1,
    );
    gfx.set_color(g.canvas.color_palette[3]);
    gfx.draw_line(x26, y26, x28, y28);
    gfx.draw_line(x30, y30, sx0, sy0);
}

/// `c.b:(IIIIILjavax/microedition/lcdui/Graphics;)V` — project the same two
/// endpoint heights and thicken the top line by one pixel on its minor axis.
fn paint_entity_double_line(
    g: &Game,
    gfx: &mut Graphics,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    packed_height: i32,
) {
    let tw = g.world.tile_w;
    let sx0 = ishr(x0.wrapping_mul(tw), 12).wrapping_sub(g.canvas.camera_x);
    let mut sy0 = ishr(y0.wrapping_mul(tw), 12).wrapping_sub(g.canvas.camera_y);
    let sx1 = ishr(x1.wrapping_mul(tw), 12).wrapping_sub(g.canvas.camera_x);
    let mut sy1 = ishr(y1.wrapping_mul(tw), 12).wrapping_sub(g.canvas.camera_y);
    gfx.set_color(g.canvas.color_palette[8]);
    gfx.draw_line(sx0, sy0, sx1, sy1);
    let h0 = (packed_height & 0xFFFF) as i16 as i32;
    let h1 = ((packed_height & MASK_HI) >> 16) as i16 as i32;
    sy0 = sy0.wrapping_sub(ishr(h0.wrapping_mul(tw), 12));
    sy1 = sy1.wrapping_sub(ishr(h1.wrapping_mul(tw), 12));
    gfx.set_color(g.canvas.color_palette[7]);
    gfx.draw_line(sx0, sy0, sx1, sy1);
    if iabs(sx0.wrapping_sub(sx1)) > iabs(iabs(sy0.wrapping_sub(sy1))) {
        gfx.draw_line(sx0, sy0.wrapping_add(1), sx1, sy1.wrapping_add(1));
    } else {
        gfx.draw_line(sx0.wrapping_add(1), sy0, sx1.wrapping_add(1), sy1);
    }
}

/// The `by2`/`b3` orientation blit shared by the two tile painters — the switch
/// in `render_tile` (`c.a:(IIILGraphics)V`) and in `render_tiles_to_buffer` /
/// `paint_tile_cell` (`c.c:(IIII)V`), which are BYTE-FOR-BYTE identical in the
/// reference (same eight cases, same offset math, same swap). `(dx, dy)` is the
/// cell's destination clip origin (`n5`/`n6` in `render_tile`; the cache cell
/// `i8`/`i9` in the cache renderer); `(src_x, src_y)` the atlas sub-rect origin;
/// `tw`/`th` the tile dimensions (`a.i`/`a.p`); `orient` (0..7) the cell's
/// orientation nibble.
///
/// All eight orientations are ported (R8), pinned exactly as the sprite common
/// block: `0` identity; the MIRROR family `1` (8372, vertical), `2` (8192,
/// horizontal), `3` (180, both); the ROTATION family `4` (16474), `5` (270), `6`
/// (90), `7` (16654), which TRANSPOSE the page — the clip rectangle becomes
/// `th × tw` and the atlas is drawn transposed at the case-specific offset. The
/// `(rev_u, rev_v)` for each rotation is the unique map that lands the cell inside
/// the swapped clip (derived from the reference offset math, never guessed).
/// Unlike the sprite blit, a tile has no anchor offset, so every case keeps the
/// clip origin at `(dx, dy)` (no destination mirror-about-anchor). Numeric shape
/// `[…ineg/isub…]` — the `- src` identity offsets and the `img_dim - src - tile`
/// mirror/rotate spans.
#[allow(clippy::too_many_arguments)]
fn blit_tile_oriented(
    gfx: &mut Graphics,
    page: &gothic_me::Image,
    dx: i32,
    dy: i32,
    src_x: i32,
    src_y: i32,
    tw: i32,
    th: i32,
    orient: i32,
) {
    let img_w = page.width(); // n20 / n21
    let img_h = page.height(); // n21 / n22
    let span_x = || img_w.wrapping_sub(src_x).wrapping_sub(tw); // img_w - src_x - a.i
    let span_y = || img_h.wrapping_sub(src_y).wrapping_sub(th); // img_h - src_y - a.p
    let (off_x, off_y, clip_w, clip_h, xform) = match orient {
        0 => (
            src_x.wrapping_neg(),
            src_y.wrapping_neg(),
            tw,
            th,
            TileXform::Flip {
                flip_h: false,
                flip_v: false,
            },
        ),
        // case 1: 8372 (FLIP_HORIZONTAL | ROTATE_180) — the vertical mirror.
        1 => (
            src_x.wrapping_neg(),
            span_y().wrapping_neg(),
            tw,
            th,
            TileXform::Flip {
                flip_h: false,
                flip_v: true,
            },
        ),
        // case 2: 8192 (FLIP_HORIZONTAL).
        2 => (
            span_x().wrapping_neg(),
            src_y.wrapping_neg(),
            tw,
            th,
            TileXform::Flip {
                flip_h: true,
                flip_v: false,
            },
        ),
        // case 3: 180 (ROTATE_180) — both.
        3 => (
            span_x().wrapping_neg(),
            span_y().wrapping_neg(),
            tw,
            th,
            TileXform::Flip {
                flip_h: true,
                flip_v: true,
            },
        ),
        // case 4: 16474 — pure transpose (clip swaps to th × tw).
        4 => (
            src_y.wrapping_neg(),
            src_x.wrapping_neg(),
            th,
            tw,
            TileXform::Transpose {
                rev_u: false,
                rev_v: false,
            },
        ),
        // case 5: 270 (ROTATE_270).
        5 => (
            span_y().wrapping_neg(),
            src_x.wrapping_neg(),
            th,
            tw,
            TileXform::Transpose {
                rev_u: true,
                rev_v: false,
            },
        ),
        // case 6: 90 (ROTATE_90).
        6 => (
            src_y.wrapping_neg(),
            span_x().wrapping_neg(),
            th,
            tw,
            TileXform::Transpose {
                rev_u: false,
                rev_v: true,
            },
        ),
        // case 7: 16654 (FLIP_VERTICAL | ROTATE_270).
        7 => (
            span_y().wrapping_neg(),
            span_x().wrapping_neg(),
            th,
            tw,
            TileXform::Transpose {
                rev_u: true,
                rev_v: true,
            },
        ),
        // The orientation nibble is FOUR bits (0..15) and the Java tableswitch
        // has NO returning default: 8..15 fall through with the offsets and
        // manipulation still 0 and the tail STILL DRAWS the page corner through
        // the tile-sized clip (crosswalk finding G-14, the tile twin — and this
        // one is reachable from real map data).
        _ => (
            0,
            0,
            tw,
            th,
            TileXform::Flip {
                flip_h: false,
                flip_v: false,
            },
        ),
    };
    let (cx, cy, cw, ch) = (
        gfx.clip_x(),
        gfx.clip_y(),
        gfx.clip_width(),
        gfx.clip_height(),
    );
    gfx.clip_rect(dx, dy, clip_w, clip_h);
    let px = dx.wrapping_add(off_x);
    let py = dy.wrapping_add(off_y);
    match xform {
        TileXform::Flip { flip_h, flip_v } => {
            if flip_h || flip_v {
                gfx.draw_image_flipped(page, px, py, TOP_LEFT, flip_h, flip_v);
            } else {
                gfx.draw_image(page, px, py, TOP_LEFT);
            }
        }
        TileXform::Transpose { rev_u, rev_v } => {
            gfx.draw_image_transposed(page, px, py, TOP_LEFT, rev_u, rev_v);
        }
    }
    gfx.set_clip(cx, cy, cw, ch);
}

/// The tile orientation-switch outcome (mirror vs transposing rotation); see
/// [`blit_tile_oriented`].
enum TileXform {
    Flip { flip_h: bool, flip_v: bool },
    Transpose { rev_u: bool, rev_v: bool },
}

/// `c.a:(IIILjavax/microedition/lcdui/Graphics;)V` — `render_tile`. Draw one raised
/// tile cell of layer `layer` (0 = low word / 1 = high word of `a.N`) at grid
/// `(col, row)`, camera-offset, straight to the screen (the elevated-tile pass of
/// [`render_world`]). All eight DirectGraphics orientations (`by2` 0–7:
/// identity / 8372 / 8192 / 180 / 16474 / 270 / 90 / 16654) are painted through
/// [`blit_tile_oriented`] — the rotation half retires the D38 boundary. Numeric
/// shape `[iand, i2s, iand, ishr, i2s, imul, iadd, imul, isub, imul, isub, ishl,
/// ishr, iand, i2b, ishl, iadd, ishr, iand, i2b, imul, iadd, imul, iadd, irem,
/// imul, idiv, irem, imul, …ineg/isub…, iadd, iadd]`.
pub fn render_tile(g: &Game, gfx: &mut Graphics, col: i32, row: i32, layer: i32) {
    let s = match layer {
        0 => (g.world.level_origin & 0xFFFF) as i16 as i32,
        1 => ((g.world.level_origin & MASK_HI) >> 16) as i16 as i32,
        _ => return, // Java: the switch default returns without drawing.
    };
    // n4 = a.b (the shared map-category / animated-page-column field, a.f56b)
    // when the page's meta-4 == 5.
    let n4 = if sm(g, s, 4) == 5 {
        g.world.map_category
    } else {
        0
    };
    // if (a[s][n4] == null) return; — checked HERE, before any coordinate math
    // (crosswalk finding G-13 family: the port resolved the page late through
    // safe gets, so a null page with out-of-range coordinates panicked on the
    // tile read where retail returns, and an out-of-range page index painted
    // nothing where retail crashes). An out-of-range `s` / a short row is the
    // faithful AIOOBE panic; a NULL slot returns. RECORDED COMPENSATION: a
    // still-absent row (`a[s]` null) also returns — retail never reaches that
    // state here because the ported map loader's mark+load pass creates the row;
    // retail's own reaction to such an impossible state would be the NPE crash.
    let page = match g.canvas.sprite_frames[s as usize].as_ref() {
        Some(row) => match row[n4 as usize].as_ref() {
            Some(img) => img,
            None => return,
        },
        None => return,
    };
    let tw = g.world.tile_w; // a.i
    let th = g.world.tile_h; // a.p
    let n5 = col.wrapping_mul(tw).wrapping_sub(g.canvas.camera_x); // n * a.i - q
    let n6 = row.wrapping_mul(th).wrapping_sub(g.canvas.camera_y); // n2 * a.p - c
    let cell = g.world.tile_map[row as usize][col as usize]; // a.b[n2][n]
    let by = (ishr(cell, layer << 4) & 0xFF) as i8 as i32; // (byte)(cell >> (n3<<4) & 0xFF)
    let by2 = (ishr(cell, 8 + (layer << 4)) & 0xF) as i8 as i32; // (byte)(cell >> 8+(n3<<4) & 0xF)
    if by < 0 {
        return;
    }
    let s2 = sm(g, s, 5); // b[s*11+5] — atlas columns
    let s3 = sm(g, s, 6); // b[s*11+6] — atlas rows
    let n7 = java_rem(by, s2).unwrap().wrapping_mul(tw); // by % s2 * a.i  (src x)
    let n8 = java_rem(java_div(by, s2).unwrap(), s3)
        .unwrap()
        .wrapping_mul(th); // by / s2 % s3 * a.p  (src y)
                           // clipRect(n5, n6, …); drawImage(page, n5 + n16, n6 + n17, TOP|LEFT, manip).
    blit_tile_oriented(gfx, page, n5, n6, n7, n8, tw, th, by2);
}

/// `c.g:([I)V` (`m99g`) — `anim_advance`. Step an entity's packed animation state
/// (`col10`). While the start-up phase counter (bits 24–31) is below 2, bump it;
/// once playing, advance the frame index (bits 0–15) and, at the last frame, either
/// loop to 0 (`0x20000` set) or clear the playing bit (`0x10000`), then stamp the
/// redraw phase (bits 24–31 = 1). No-op unless the animation is armed (`0x10000`).
/// Numeric shape `[iand, ishr, iand, i2b, iand, i2s, imul, iadd, iinc, iand, iand,
/// ior, iand, iand, i2s, iand, ior, iand, ior, iinc, iand, i2b, ishl, iand, ior]`.
fn anim_advance(g: &mut Game, er: EntityRef) {
    let col10 = entity_row(g, er)[10];
    if (col10 & 0x10000) == 0 {
        return;
    }
    let n = ishr(col10, 24) & 0xFF; // nArray[10] >> 24 & 0xFF
    if n >= 2 {
        // s = b[w[nArray[4]][1] * 11 + 5] — the frame count of the played sprite.
        let col4 = entity_row(g, er)[4] as usize;
        let sprite = g.canvas.def_w[col4][1];
        let s = g.canvas.sprite_meta[(sprite.wrapping_mul(11).wrapping_add(5)) as usize] as i32;
        let n2 = (col10 & 0xFFFF).wrapping_add(1); // ++n2
        let r = entity_row_mut(g, er);
        if n2 >= s {
            if (r[10] & 0x20000) != 0 {
                r[10] &= MASK_HI; // nArray[10] & 0xFFFF0000; then |= 0 (a bytecode no-op)
            } else {
                r[10] &= 0xFFFEFFFFu32 as i32; // clear the playing bit (0x10000)
            }
        } else {
            r[10] &= MASK_HI;
            r[10] |= (n2 as i16 as i32) & 0xFFFF; // (short)n2 & 0xFFFF
        }
        r[10] &= 0xFFFFFF; // clear the phase byte
        r[10] |= 0x1000000; // phase = 1 (needs redraw)
        return;
    }
    // n < 2: bump the start-up phase counter.
    let r = entity_row_mut(g, er);
    r[10] &= 0xFFFFFF;
    // nArray[10] |= (byte)(++n) << 24 & 0xFF000000
    let np = (n.wrapping_add(1)) as i8 as i32;
    r[10] |= np.wrapping_shl(24) & (0xFF000000u32 as i32);
}

/// `c.d`'s entry guard: `((HG.f39l && HG.f40a > 17) || !HG.f39l) && !f221q &&
/// HG.v == 0`. True when the world (not a fullscreen menu/overlay) should paint.
fn world_render_guard(g: &Game) -> bool {
    ((g.shell.hud_overlay_active && g.shell.current_menu_id > 17) || !g.shell.hud_overlay_active)
        && !g.canvas.in_conversation
        && g.shell.menu_flags == 0
}

/// `c.q:(Ljavax/microedition/lcdui/Graphics;)V` — `render_overworld`, the
/// in-world render taken when `w[11] == 0`. Draw the tile background (`c.p`),
/// project the player's reference point and draw it as sprite `134` (`c.b`), then
/// the info plate. With the shell/menu overlay down, the quickslot modal additionally
/// paints its status frame + eight-slot bar, and a message box paints last.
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
    paint_info_plate(g, gfx); // c.a(graphics)
    if !g.shell.hud_overlay_active {
        if g.canvas.quickslot_use_open || g.canvas.quickslot_assign_open {
            paint_status_bars(g, gfx, 0); // c.b(graphics, 0)
            paint_quickslot_bar(g, gfx); // c.i(graphics)
        }
        if g.canvas.in_message_box {
            paint_message_box(g, gfx); // c.l(graphics)
        }
    }
    gfx.set_clip(0, 0, g.canvas.screen_width, g.canvas.screen_height);
}

/// `c.a:(Ljavax/microedition/lcdui/Graphics;)V` (c.java:10927) — the OVERWORLD
/// info-plate HUD (the top level-name banner). Paint the plate rectangle (the outer
/// bevel `F[21]`/`F[20]` + the `F[19]` fill), then the level-name TEXT
/// (`draw_text_line(location_banner, region 11, font 2)`) which now renders glyphs
/// through the ported text chain + the substitute face. The plate corner sprites
/// (`155`/`152`) paint in their identity orientations; the two mirrored corners
/// (transforms 2/3) now paint the ported Nokia MIRROR blits (the horizontal flip
/// 8192 and the both-flip 180, ported in `draw_sprite` this increment — D23/D38).
///
/// The plate rectangle height (`hud_top_margin`, `c.u`) and the region-11
/// activation are produced by the plate-layout builder `c.m:()V`
/// ([`crate::shell_text`] notes it), which is one of `finish_build_level`'s collapsed
/// builders (recorded). Until it runs, `hud_top_margin == 0` and region 11 is
/// inactive, so the plate paints degenerately (the negative-height rects draw
/// nothing and `draw_text_line` early-returns) — faithful: no banner shows until a
/// region is entered. The action bar (`if (Q >= 0 && !r && !h)`, `hud_action_id`
/// init -1) paints the bottom interaction strip: the sprite-146 base, the 136/3
/// crest, the icon rail (138 + the `quest_marker_icon` glyph, `ax`), and the
/// action-name plate via [`paint_conversation_header`] with the `315 + Q` text.
fn paint_info_plate(g: &mut Game, gfx: &mut Graphics) {
    let ac = g.canvas.screen_width; // aC
    let l = g.canvas.screen_height; // l
    let u = g.canvas.hud_top_margin; // u (f252u)
    gfx.set_clip(0, 0, ac, l);
    gfx.set_color(g.canvas.color_palette[21]); // F[21]
    gfx.draw_rect(0, 0, ac.wrapping_sub(1), u.wrapping_sub(1));
    gfx.set_color(g.canvas.color_palette[20]); // F[20]
    gfx.draw_rect(1, 1, ac.wrapping_sub(3), u.wrapping_sub(3));
    gfx.set_color(g.canvas.color_palette[19]); // F[19]
    gfx.fill_rect(2, 2, ac.wrapping_sub(4), u.wrapping_sub(4));
    gfx.set_color(g.canvas.color_palette[18]); // F[18]
    let banner = g.canvas.location_banner.clone().unwrap_or_default(); // c.d
    crate::text::draw_text_line(g, gfx, &banner, 11, 2); // c.a(d, 11, 2, graphics)
    gfx.set_clip(0, 0, ac, l);
    // if (l(155) && l(152)) { the four bevel corner sprites }
    if load_sprite_frame_default(g, 155) && load_sprite_frame_default(g, 152) {
        let b1672 = sprite_meta_at(g, 1672);
        let b1673 = sprite_meta_at(g, 1673);
        draw_sprite_frame(g, gfx, 1, 1, 152, 0); // identity
        draw_sprite_frame_t(g, gfx, ac.wrapping_sub(1), 1, 152, 0, 0, 2); // flip (D38)
        draw_sprite_frame_t(g, gfx, 0, u.wrapping_sub(b1673), 155, 0, 0, 0); // identity
        draw_sprite_frame_t(
            g,
            gfx,
            ac.wrapping_sub(b1672).wrapping_sub(1),
            u.wrapping_sub(b1673).wrapping_sub(1),
            152,
            0,
            0,
            3,
        ); // flip (D38)
    }
    // if (Q < 0 || r || h) return; — the action bar, dormant while no interaction
    // is offered (hud_action_id init -1) and suppressed under the quickslot modals.
    if g.canvas.hud_action_id < 0 || g.canvas.quickslot_assign_open || g.canvas.quickslot_use_open {
        return;
    }
    load_sprite_frame_default(g, g.canvas.quest_marker_icon); // l(ax) — result discarded
    draw_sprite_frame(g, gfx, 0, l, 146, 0); // a(0, l, 146, 0, graphics)
    draw_sprite_frame(g, gfx, sprite_meta_at(g, 1606) >> 1, l, 136, 3); // the crest
    let i2 = l.wrapping_sub(sprite_meta_at(g, 1607)); // int i2 = l - b[1607]
    if g.canvas.quest_marker_icon >= 0 {
        draw_sprite_frame(g, gfx, 0, i2, 138, 0); // the icon rail
        draw_sprite_frame(
            g,
            gfx,
            sprite_meta_at(g, 1518),
            i2,
            g.canvas.quest_marker_icon,
            0,
        ); // 0 + b[1518]
    }
    // a(graphics, ax, HG.a(315 + Q)); — the action-name plate.
    let text = crate::shell_localization::localized_text(g, 315 + g.canvas.hud_action_id);
    paint_conversation_header(g, gfx, g.canvas.quest_marker_icon, &text);
}

/// `c.o:(Ljavax/microedition/lcdui/Graphics;)V` — the interaction/target MARKER: the
/// sprite-137 pointer over the currently-probed world object (`ai` =
/// [`interaction_target_id`](Game)) drawn in frame `V` = [`pick_object_style`](Game).
/// Gated on the probe key [`pick_object_kind`](Game) (`c.b`, jadx `f148b`) `>= 0` —
/// dormant (`-1`) until the interaction probe ([`pick_object_at_tile`](crate::world::pick_object_at_tile))
/// resolves an object. Closes the write-only probe key inc-38-B stamped (R7/R14).
///
/// Two branches (jadx-exact): the Mascot-animation branch (`col3 & 4`) anchors the
/// pointer via the Mascot frame table `m96a` (a documented boundary — see below); the
/// common object branch projects the entity ([`entity_project`], `a.a(nArray, E)`),
/// offsets by the descriptor's sprite anchor (`f175b[s*11+1] + 5`) and — for a
/// non-door (`col3 & 0x1000 == 0`) — the entity's packed col-5 anchor, then blits
/// sprite 137 through the world-space [`draw_sprite_frame_world`] (`c.b`, camera-relative).
/// Numeric shape `[imul, ishr, isub, imul, ishr, iand, i2s, imul, iadd, iadd, iand,
/// ishr, i2s, iadd, iand, i2s, iadd, isub]`.
fn hud_target_marker(g: &mut Game, gfx: &mut Graphics) {
    // if (f148b >= 0) — the probe key. Dormant at -1 (no object under the probe).
    if g.canvas.pick_object_kind < 0 {
        return;
    }
    let row = entity_row(g, g.world.entities[g.canvas.interaction_target_id as usize]).clone(); // a.d[ai]
    let a_i = g.world.tile_w; // a.i
    let v = g.canvas.pick_object_style; // V — the sprite-137 frame index
    if (row[3] & 4) != 0 {
        // The Mascot-animation anchor branch (live since batch 8):
        //   a((nArray[4]*a.i>>12) - q, ((nArray[5]*a.i>>12) - c) + (m96a(nArray, true)[1] - 5),
        //     137, V, graphics);
        let anchor = crate::model::mascot_frame_anchor(g, &row, true)
            .expect("m96a on a flag-4 model row (retail NPEs on null)");
        let a_i = g.world.tile_w;
        let x = ishr(row[4].wrapping_mul(a_i), 12).wrapping_sub(g.canvas.camera_x);
        let y = ishr(row[5].wrapping_mul(a_i), 12)
            .wrapping_sub(g.canvas.camera_y)
            .wrapping_add((anchor[1] as i32).wrapping_sub(5));
        draw_sprite_frame(g, gfx, x, y, 137, v);
        return;
    }
    // a.a(nArray, E): project to [x, y, z]; n2 = E[0]*a.i>>12, n3 = (E[1]-E[2])*a.i>>12.
    let e = entity_project(&row);
    let mut n2 = ishr(e[0].wrapping_mul(a_i), 12);
    let n3 = ishr(e[1].wrapping_sub(e[2]).wrapping_mul(a_i), 12);
    // n = f175b[(short)(c.a(nArray)[1] & 0xFFFF) * 11 + 1] + 5 — the descriptor's
    // sprite-anchor row in `sprite_meta`. A probe target always resolves a descriptor.
    let desc1 = entity_descriptor(g, &row)
        .map(|d| d[1])
        .expect("interaction-marker target resolves a descriptor (c.a(nArray))");
    let s = (desc1 & 0xFFFF) as i16 as i32;
    let mut n = sm(g, s, 1).wrapping_add(5);
    if (row[3] & 0x1000) == 0 {
        // Non-door: offset by the entity's packed col-5 anchor (hi -> n, lo -> n2).
        n = n.wrapping_add(((row[5] & MASK_HI) >> 16) as i16 as i32);
        n2 = n2.wrapping_add((row[5] & 0xFFFF) as i16 as i32);
    }
    // c.b(n2, n3 - n, 137, V, graphics): the WORLD-space blit (subtracts the camera),
    // identity transform, frame V.
    draw_sprite_frame_world(g, gfx, n2, n3.wrapping_sub(n), 137, 0, v, 0);
}

/// `c.e:(Ljavax/microedition/lcdui/Graphics;)V` — the combat-target RETICLE: four
/// sprite-151 corner brackets around the locked target's Mascot-frame bounds.
fn hud_target_reticle(g: &mut Game, gfx: &mut Graphics) {
    if g.canvas.combat_target == -1 {
        return;
    }
    let row = entity_row(g, g.world.entities[g.canvas.combat_target as usize]).clone();
    let tile_w = g.world.tile_w;
    let x = ishr(row[4].wrapping_mul(tile_w), 12);
    let y = ishr(row[5].wrapping_mul(tile_w), 12);
    let frame = if g.canvas.has_combat_target { 1 } else { 0 };
    let bounds = crate::model::mascot_frame_anchor(g, &row, true)
        .expect("combat reticle target resolves a Mascot frame (retail NPEs on null)");
    draw_sprite_frame_world(
        g,
        gfx,
        x.wrapping_add(bounds[0] as i32),
        y.wrapping_add(bounds[1] as i32),
        151,
        0,
        frame,
        0,
    );
    draw_sprite_frame_world(
        g,
        gfx,
        x.wrapping_add(bounds[2] as i32),
        y.wrapping_add(bounds[1] as i32),
        151,
        0,
        frame,
        2,
    );
    draw_sprite_frame_world(
        g,
        gfx,
        x.wrapping_add(bounds[2] as i32),
        y.wrapping_add(bounds[3] as i32),
        151,
        0,
        frame,
        3,
    );
    draw_sprite_frame_world(
        g,
        gfx,
        x.wrapping_add(bounds[0] as i32),
        y.wrapping_add(bounds[3] as i32),
        151,
        0,
        frame,
        1,
    );
}

/// `c.c:(Ljavax/microedition/lcdui/Graphics;)V` — the GAMEPLAY HUD chrome: the
/// health/mana bar frame ([`paint_status_bars`], `c.b(graphics,0)`), then the
/// interaction sub-plates (`c.i`/`c.j`), the status plate (`c.k`), and the two
/// bottom sprite-136 caps. The bars + the identity panel/cap sprites paint; the deep
/// sub-plates are guarded boundaries (dormant on the common frame).
fn paint_gameplay_hud(g: &mut Game, gfx: &mut Graphics) {
    paint_status_bars(g, gfx, 0); // c.b(graphics, 0)
                                  // if (f136h || f137r) i(graphics); else if (ae == -1) j(graphics);
    if g.canvas.quickslot_use_open || g.canvas.quickslot_assign_open {
        paint_quickslot_bar(g, gfx); // c.i(graphics) (batch 6)
    } else if g.canvas.combat_target == -1 {
        hud_interaction_prompt(g, gfx); // c.j(graphics)
    }
    paint_target_plate(g, gfx); // c.k(graphics)
    gfx.set_clip(0, 0, g.canvas.screen_width, g.canvas.screen_height);
    // a(f175b[1606] >> 1, l, 136, 2, graphics);  a(aC - (f175b[1606] >> 1), l, 136, 1, graphics);
    // The two caps draw UNCONDITIONALLY — the bytecode carries NO
    // load_sprite_frame_default(136) here; retail relies on draw_sprite_frame safely
    // no-opping an unloaded sprite (regions[136] == None). The port had wrapped these
    // in `if load_sprite_frame_default(g, 136)`, a G-43-class added guard that also
    // force-loaded 136 every HUD frame (a side effect retail never performs). G-180.
    let cap_off = ishr(sprite_meta_at(g, 1606), 1); // f175b[1606] >> 1
    let l = g.canvas.screen_height;
    draw_sprite_frame(g, gfx, cap_off, l, 136, 2);
    draw_sprite_frame(
        g,
        gfx,
        g.canvas.screen_width.wrapping_sub(cap_off),
        l,
        136,
        1,
    );
}

/// `c.b:(Ljavax/microedition/lcdui/Graphics;)V` — `paint_lockpick_overlay`
/// (batch 6; nee the N-3 mislabel paint_quick_item_overlay): the first-ever
/// open (progress bit 2:1 set, 2:128 clear) shows the hint conversation (name
/// 174, line 463 by speaker 126 — the world-talk path) and latches 2:128; else
/// the full-screen wash, the shackle (160 caps + 161 body), the per-pin column
/// (162 rails, the passed-164 overlay, the current-168 marker), the passed
/// pins' tooth run (165 toward the pattern side), the pick tips (167) and
/// shafts (166), the top cap (163), the pick-count chip (137 frame 6) with the
/// " x N" caption in font 2, the status bars, and the bottom-right 136 cap.
fn paint_lockpick_overlay(g: &mut Game, gfx: &mut Graphics) {
    if (g.canvas.progress_mask_d[2] & 0x80) == 0 && (g.canvas.progress_mask_d[2] & 1) != 0 {
        g.canvas.conversation_name_id = 174; // n = 174
        g.canvas.dialogue_from_world_e = true; // e = true
                                               // a(126, 463, null) — the null-slot world-talk open; the grace timer
                                               // never arms on a null slot, so the clock argument is dead here (the
                                               // paint path carries no clock — D9 reviewed).
        crate::canvas::start_conversation(g, 126, 463, None, &gothic_jvm::VirtualClock::new(0));
        g.canvas.progress_mask_d[2] |= 0x80;
        return;
    }
    let (ac, l) = (g.canvas.screen_width, g.canvas.screen_height);
    gfx.set_clip(0, 0, ac, l);
    gfx.set_color(g.canvas.color_palette[3]);
    gfx.fill_rect(0, 0, ac, l);
    let cx = ishr(ac, 1);
    let pin_h = sprite_meta_at(g, 1838) + 5;
    let stack_h = pin_h * g.canvas.lockpick_pattern_len
        + sprite_meta_at(g, 1772)
        + sprite_meta_at(g, 1794)
        + ishr(sprite_meta_at(g, 1805), 1);
    let base_y = stack_h
        + ishr(
            l - (stack_h + sprite_meta_at(g, 1607) + sprite_meta_at(g, 1387)),
            1,
        );
    let cap_dx = java_div(sprite_meta_at(g, 1760), sprite_meta_at(g, 1765)).unwrap();
    draw_sprite_frame(g, gfx, ishr(ac, 1) + 3 * cap_dx, base_y, 160, 0);
    draw_sprite_frame(g, gfx, ishr(ac, 1) - 4 * cap_dx, base_y, 160, 1);
    gfx.set_clip(10, 0, ac - 20, ac);
    draw_sprite_frame(g, gfx, cx, base_y, 161, 0);
    let mut y = base_y - sprite_meta_at(g, 1772);
    let mut pin = 0i32;
    while pin < g.canvas.lockpick_pattern_len {
        let right = (g.canvas.lockpick_pattern & 1i32.wrapping_shl(pin as u32)) != 0;
        let reach = if g.canvas.lockpick_progress > pin {
            ishr(
                ishr(ac - sprite_meta_at(g, 1782), 1) - sprite_meta_at(g, 1837) - 10,
                1,
            )
        } else {
            ishr(ac - sprite_meta_at(g, 1782), 1) - sprite_meta_at(g, 1837) - 10
        };
        let mut rail = 0i32;
        while rail < pin_h {
            draw_sprite_frame(g, gfx, ishr(ac, 1), y - rail, 162, 0);
            if g.canvas.lockpick_progress > pin {
                draw_sprite_frame(g, gfx, ishr(ac, 1), y - rail, 164, 0);
            } else if g.canvas.lockpick_progress == pin {
                draw_sprite_frame(g, gfx, ishr(ac, 1), y, 168, 0);
            }
            rail += sprite_meta_at(g, 1805);
        }
        let mut tip = ishr(sprite_meta_at(g, 1782), 1);
        if g.canvas.lockpick_progress > pin {
            let mut tooth = 0i32;
            while tooth < reach {
                if right {
                    draw_sprite_frame(g, gfx, ishr(ac, 1) + tip, y, 165, 0);
                } else {
                    draw_sprite_frame_t(g, gfx, ishr(ac, 1) - tip, y, 165, 0, 0, 2);
                }
                tip += sprite_meta_at(g, 1815);
                tooth += sprite_meta_at(g, 1815);
            }
        }
        let mut shift_l = 0i32;
        let mut shift_r = 0i32;
        if g.canvas.lockpick_progress > pin {
            if right {
                shift_r = tip - ishr(sprite_meta_at(g, 1782), 1);
            } else {
                shift_l = tip - ishr(sprite_meta_at(g, 1782), 1);
            }
        }
        draw_sprite_frame(g, gfx, ishr(ac, 1) + tip - shift_l, y, 167, 0);
        draw_sprite_frame_t(g, gfx, ishr(ac, 1) - tip + shift_r, y, 167, 0, 0, 2);
        let mut shaft = tip + sprite_meta_at(g, 1837);
        let mut run = 0i32;
        while run < reach {
            if g.canvas.lockpick_progress > pin {
                if right {
                    draw_sprite_frame_t(
                        g,
                        gfx,
                        ishr(ac, 1)
                            - run
                            - ishr(sprite_meta_at(g, 1782), 1)
                            - sprite_meta_at(g, 1837),
                        y,
                        166,
                        0,
                        0,
                        2,
                    );
                } else {
                    draw_sprite_frame(
                        g,
                        gfx,
                        ishr(ac, 1)
                            + run
                            + ishr(sprite_meta_at(g, 1782), 1)
                            + sprite_meta_at(g, 1837),
                        y,
                        166,
                        0,
                    );
                }
            }
            draw_sprite_frame(g, gfx, ishr(ac, 1) + shaft, y, 166, 0);
            draw_sprite_frame_t(g, gfx, ishr(ac, 1) - shaft, y, 166, 0, 0, 2);
            shaft += sprite_meta_at(g, 1826);
            run += sprite_meta_at(g, 1826);
        }
        y -= pin_h;
        pin += 1;
    }
    draw_sprite_frame(
        g,
        gfx,
        ishr(ac, 1),
        y - ishr(sprite_meta_at(g, 1805), 1),
        163,
        0,
    );
    gfx.set_clip(0, 0, ac, l);
    let line_h = g.canvas.sprite_meta[1508];
    let mut chip_h = line_h as i32;
    if (line_h as i32) < (((g.canvas.font_metrics[2] >> 16) & 0xFF) as i8 as i32) {
        chip_h = ((g.canvas.font_metrics[2] >> 16) & 0xFF) as i8 as i32;
    }
    let text_y = l - sprite_meta_at(g, 1607) - ishr(chip_h, 1) - 5;
    let caption = g.canvas.lockpick_caption.clone().unwrap_or_default(); // a null caption would NPE in retail
    let font2 = g.canvas.fonts[2].expect("fonts[2] loaded"); // a[2]
    let chip_x = ac
        - font2.string_width(&caption)
        - ishr(
            java_div(sprite_meta_at(g, 1507), sprite_meta_at(g, 1512)).unwrap(),
            1,
        )
        - 5;
    draw_sprite_frame(g, gfx, chip_x, text_y, 137, 6);
    gfx.set_color(g.canvas.color_palette[5]);
    gfx.set_font(font2);
    gfx.draw_string(
        &caption,
        chip_x
            + ishr(
                java_div(sprite_meta_at(g, 1507), sprite_meta_at(g, 1512)).unwrap(),
                1,
            )
            + ((g.canvas.font_metrics[2] & 0xFF) as i8 as i32),
        text_y - ishr(chip_h, 1) + (((g.canvas.font_metrics[2] >> 8) & 0xFF) as i8 as i32),
        20,
    );
    paint_status_bars(g, gfx, 1); // b(graphics, 1)
    draw_sprite_frame(g, gfx, ac - ishr(sprite_meta_at(g, 1606), 1), l, 136, 1);
}

/// `c.i:(Ljavax/microedition/lcdui/Graphics;)V` — `paint_quickslot_bar`
/// (batch 6): each of the eight cells draws sprite 150 frame 49 (empty /
/// unbound / voided) or the bound item's descriptor col-2 icon frame; the
/// active slot (`w[40]`) overdraws frame 59; then the caption box.
fn paint_quickslot_bar(g: &mut Game, gfx: &mut Graphics) {
    let active = g.canvas.player_state[40];
    for slot in 0..8i32 {
        let packed = g.canvas.player_state[(31 + slot) as usize];
        let cat = (packed & 0xFFFF) as i16 as i32;
        let idx = ((packed & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
        let px = g.canvas.quickslot_slot_pos[(slot << 1) as usize] as i32;
        let py = g.canvas.quickslot_slot_pos[((slot << 1) + 1) as usize] as i32;
        if cat == -1
            || idx == -1
            || (g.canvas.player_state[39] & 1i32.wrapping_shl(slot as u32)) == 0
            || g.canvas.inventory[cat as usize][idx as usize][4] == -1
        {
            draw_sprite_frame(g, gfx, px, py, 150, 49);
        } else {
            let frame =
                crate::world::entity_descriptor(g, &g.canvas.inventory[cat as usize][idx as usize])
                    .expect("a bound quickslot item has a descriptor")[2];
            draw_sprite_frame(g, gfx, px, py, 150, frame);
        }
    }
    let ax = g.canvas.quickslot_slot_pos[(active << 1) as usize] as i32;
    let ay = g.canvas.quickslot_slot_pos[((active << 1) + 1) as usize] as i32;
    draw_sprite_frame(g, gfx, ax, ay, 150, 59);
    paint_quickslot_caption(g, gfx); // r(graphics)
}

/// `c.r:(Ljavax/microedition/lcdui/Graphics;)V` — `paint_quickslot_caption`
/// (batch 6): the 22/23 palette double border, the 24 fill, the 25 text
/// color, then the caption line into scroll region 5.
pub(crate) fn paint_quickslot_caption(g: &mut Game, gfx: &mut Graphics) {
    let (x, y, w, h) = (
        g.canvas.quickslot_caption_x as i32,
        g.canvas.quickslot_caption_y as i32,
        g.canvas.quickslot_caption_w as i32,
        g.canvas.quickslot_caption_h as i32,
    );
    gfx.set_color(g.canvas.color_palette[22]);
    gfx.draw_rect(x - 1, y - 1, w + 2, h + 2);
    gfx.set_color(g.canvas.color_palette[23]);
    gfx.draw_rect(x - 2, y - 2, w + 2, h + 2);
    gfx.set_color(g.canvas.color_palette[24]);
    gfx.fill_rect(x, y, w, h);
    gfx.set_color(g.canvas.color_palette[25]);
    let caption = g.canvas.quickslot_info_text.clone().unwrap_or_default(); // a null caption would NPE in retail
    crate::text::draw_text_line(g, gfx, &caption, 5, 1);
}

/// `c.j:(Ljavax/microedition/lcdui/Graphics;)V` — the interaction PROMPT box (the
/// `f150i` tooltip in a palette-5/6/7/8 bevelled panel above the bottom chrome).
fn hud_interaction_prompt(g: &mut Game, gfx: &mut Graphics) {
    if g.canvas.pick_object_kind < 0 {
        return;
    }
    let tooltip = g
        .canvas
        .tooltip_text
        .clone()
        .expect("an active interaction probe has a tooltip String (retail NPEs on null)");
    if tooltip.is_empty() {
        return;
    }
    let (ac, l) = (g.canvas.screen_width, g.canvas.screen_height);
    gfx.set_clip(0, 0, ac, l);
    let n = (g.canvas.sprite_meta[1518] as i32)
        .wrapping_add(g.canvas.sprite_meta[1386] as i32)
        .wrapping_add(5);
    let n2 = (((ishr(g.canvas.font_metrics[1], 16) & 0xFF) as i8) as i32)
        .wrapping_add(4)
        .wrapping_add(5)
        .wrapping_sub(1);
    let mut n3 = l.wrapping_sub(
        (g.canvas.sprite_meta[1387] as i32)
            .wrapping_add(g.canvas.sprite_meta[1607] as i32)
            .wrapping_sub(7),
    );
    let n4 = ac.wrapping_sub(2i32.wrapping_mul(n)).wrapping_sub(1);
    let n5 = l.wrapping_sub(n2.wrapping_add(5));
    if n3 > n5 {
        n3 = n5;
    }
    gfx.set_color(g.canvas.color_palette[8]);
    gfx.fill_rect(n, n3, n4, n2);
    gfx.set_color(g.canvas.color_palette[5]);
    gfx.draw_line(n, n3, n.wrapping_add(n4), n3);
    gfx.draw_line(n, n3, n, n3.wrapping_add(n2));
    gfx.set_color(g.canvas.color_palette[6]);
    gfx.draw_line(
        n.wrapping_add(1),
        n3.wrapping_add(1),
        n.wrapping_add(n4),
        n3.wrapping_add(1),
    );
    gfx.draw_line(
        n.wrapping_add(1),
        n3.wrapping_add(1),
        n.wrapping_add(1),
        n3.wrapping_add(n2).wrapping_sub(1),
    );
    gfx.draw_line(
        n.wrapping_add(n4).wrapping_add(1),
        n3,
        n.wrapping_add(n4).wrapping_add(1),
        n3.wrapping_add(n2).wrapping_add(1),
    );
    gfx.draw_line(
        n,
        n3.wrapping_add(n2).wrapping_add(1),
        n.wrapping_add(n4).wrapping_add(1),
        n3.wrapping_add(n2).wrapping_add(1),
    );
    gfx.set_color(g.canvas.color_palette[7]);
    gfx.draw_line(
        n.wrapping_add(1),
        n3.wrapping_add(n2),
        n.wrapping_add(n4),
        n3.wrapping_add(n2),
    );
    gfx.draw_line(
        n.wrapping_add(n4),
        n3.wrapping_add(1),
        n.wrapping_add(n4),
        n3.wrapping_add(n2),
    );
    gfx.set_color(g.canvas.color_palette[5]);
    crate::text::draw_text_line(g, gfx, &tooltip, 6, 1);
}

/// `c.k:(Ljavax/microedition/lcdui/Graphics;)V` — `paint_target_plate` (batch 6;
/// the earlier hud_status_plate guess described a channel/cast readout): the
/// TARGET NAME + HP plate at the top of the screen — early-return while the
/// label is `None`; the 14/15 double border, the 17 back fill, the 16 HP fill
/// (`target_plate_fill` wide), and the 18-colored label into scroll region 4.
fn paint_target_plate(g: &mut Game, gfx: &mut Graphics) {
    if g.canvas.target_plate_text.is_none() {
        return;
    }
    let (ac, l) = (g.canvas.screen_width, g.canvas.screen_height);
    gfx.set_clip(0, 0, ac, l);
    let (x, w, h) = (
        g.canvas.target_plate_x,
        g.canvas.target_plate_w,
        g.canvas.target_plate_h,
    );
    gfx.set_color(g.canvas.color_palette[15]);
    gfx.draw_rect(x - 1, 3, w + 2, h + 2);
    gfx.set_color(g.canvas.color_palette[14]);
    gfx.draw_rect(x - 2, 2, w + 2, h + 2);
    gfx.set_color(g.canvas.color_palette[17]);
    gfx.fill_rect(x, 4, w, h);
    gfx.set_color(g.canvas.color_palette[16]);
    let fill = g.canvas.target_plate_fill;
    gfx.fill_rect(x, 4, fill, h);
    gfx.set_color(g.canvas.color_palette[18]);
    let label = g.canvas.target_plate_text.clone().unwrap_or_default();
    crate::text::draw_text_line(g, gfx, &label, 4, 2);
}

/// `c.b:(Ljavax/microedition/lcdui/Graphics;I)V` — the health/mana bar FRAME. `i2`
/// selects which sides draw (`z2` = left, `i2 ∈ {0,1}`; `z3` = right, `i2 ∈ {0,2}`).
/// The left panel draws the frame sprites (146/138/126, identity) then the HEALTH bar
/// ([`paint_health_bar`], `c.m`); the right panel draws its frame then the MANA bar
/// ([`paint_mana_bar`], `c.a(graphics,0)`). The mirrored panel sprites (transform
/// 2) now paint the ported Nokia horizontal-mirror blit (`draw_sprite`, D23/D38).
/// The right-panel weapon icon is selected from the equipped weapon class/ammunition,
/// then overridden by an equipped spell's def-u kind.
pub(crate) fn paint_status_bars(g: &mut Game, gfx: &mut Graphics, i2: i32) {
    let z2 = i2 == 0 || i2 == 1;
    let z3 = i2 == 0 || i2 == 2;
    gfx.set_clip(0, 0, g.canvas.screen_width, g.canvas.screen_height);
    let l = g.canvas.screen_height;
    let ac = g.canvas.screen_width;
    if z2 {
        draw_sprite_frame(g, gfx, 0, l, 146, 0);
        let i5 = l.wrapping_sub(sprite_meta_at(g, 1607));
        draw_sprite_frame(g, gfx, 0, i5, 138, 0);
        let px = sprite_meta_at(g, 1518); // 0 + f175b[1518]
        draw_sprite_frame(g, gfx, px, i5, 126, 0);
        paint_health_bar(g, gfx); // c.m(graphics)
    }
    // a(aC, l, 146, 0, 0, 2, graphics); — the mirrored cap (transform 2 ⇒ ported horizontal flip).
    draw_sprite_frame_t(g, gfx, ac, l, 146, 0, 0, 2);
    if z3 {
        let i7 = l.wrapping_sub(sprite_meta_at(g, 1607));
        // a(aC, i7, 138, 0, 0, 2, graphics); — mirrored (transform 2 ⇒ ported horizontal flip).
        draw_sprite_frame_t(g, gfx, ac, i7, 138, 0, 0, 2);
        let i8 = ac.wrapping_sub(sprite_meta_at(g, 1518));
        let weapon = crate::npc::equipped_weapon(g);
        let weapon_class = crate::npc::weapon_class(g, weapon.as_deref());
        let mut icon = match weapon_class {
            0 | 1 => 140,
            2 => {
                let ammo = (g.canvas.player_state[53] & 0xFFFF) as i16 as i32;
                if ammo == 0 {
                    143
                } else if ammo <= 10 {
                    142
                } else {
                    141
                }
            }
            3 => {
                let ammo =
                    ishr(g.canvas.player_state[53] & (0xFFFF0000u32 as i32), 16) as i16 as i32;
                if ammo == 0 {
                    143
                } else if ammo <= 10 {
                    142
                } else {
                    141
                }
            }
            _ => 139,
        };
        if g.canvas.player_state[45] != -1 {
            let spell_slot = g.canvas.player_state[45] as usize;
            let descriptor = entity_descriptor(g, &g.canvas.inventory[4][spell_slot])
                .expect("an equipped spell slot resolves a descriptor");
            icon = if descriptor[8] == 0 { 145 } else { 144 };
        }
        draw_sprite_frame(g, gfx, i8, i7, icon, 0);
        paint_mana_bar(g, gfx, 0); // a(graphics, 0)
    }
}

/// `c.m:(Ljavax/microedition/lcdui/Graphics;)V` — the HEALTH bar: a 5-px-wide red
/// (`0xFF0000`) `fillRect` at the bottom-left of the frame, its height scaled from the
/// player's HP (`w[12]` low/high shorts) over a 32-px track. Guarded on the frame
/// sprites (146/139) being loaded, since the track offset reads their region heights
/// (`f176c[146][4]`/`f176c[139][4]`). Numeric shape `just numeric-shape --show
/// c.m:(Ljavax/microedition/lcdui/Graphics;)V` (R8).
fn paint_health_bar(g: &mut Game, gfx: &mut Graphics) {
    // if (l(146) && l(139)) { ... }
    if load_sprite_frame_default(g, 146) && load_sprite_frame_default(g, 139) {
        let h146 = region_height(g, 146);
        let h139 = region_height(g, 139);
        let i3 = g.canvas.screen_height.wrapping_sub(h146).wrapping_sub(h139);
        let s2 = (g.canvas.player_state[12] & 0xFFFF) as i16 as i32;
        let s3 = (ishr(g.canvas.player_state[12] & (0xFFFF0000u32 as i32), 16)) as i16 as i32;
        let i4 = if s3 == 0 {
            32
        } else {
            java_div(32i32.wrapping_mul(s2), s3).unwrap()
        };
        gfx.set_color(16711680); // 0xFF0000, red
        gfx.fill_rect(
            33,
            i3.wrapping_add(2).wrapping_add(32).wrapping_sub(i4),
            5,
            i4,
        );
    }
}

/// `c.a:(Ljavax/microedition/lcdui/Graphics;I)V` — the MANA/energy bar: a 5-px-wide
/// blue (`0x8080FF`) `fillRect` at the bottom-right of the frame, its height scaled
/// from `w[13]` over a 32-px track, offset by `i2`. Guarded on the frame sprites
/// (138/126/146/139) being loaded (its position reads their region widths/heights).
/// Numeric shape `just numeric-shape --show c.a:(Ljavax/microedition/lcdui/Graphics;I)V`.
fn paint_mana_bar(g: &mut Game, gfx: &mut Graphics, i2: i32) {
    // if (l(138) && l(126) && l(146) && l(139)) { ... }
    if load_sprite_frame_default(g, 138)
        && load_sprite_frame_default(g, 126)
        && load_sprite_frame_default(g, 146)
        && load_sprite_frame_default(g, 139)
    {
        let w138 = region_width(g, 138);
        let w126 = region_width(g, 126);
        let h146 = region_height(g, 146);
        let h139 = region_height(g, 139);
        let i3 = g.canvas.screen_width.wrapping_sub(w138).wrapping_sub(w126);
        let i4 = g.canvas.screen_height.wrapping_sub(h146).wrapping_sub(h139);
        let s2 = (g.canvas.player_state[13] & 0xFFFF) as i16 as i32;
        let s3 = (ishr(g.canvas.player_state[13] & (0xFFFF0000u32 as i32), 16)) as i16 as i32;
        let i5 = if s3 == 0 {
            32
        } else {
            java_div(32i32.wrapping_mul(s2), s3).unwrap()
        };
        gfx.set_color(8421631); // 0x8080FF, blue
        gfx.fill_rect(
            i3.wrapping_add(2).wrapping_add(i2),
            i4.wrapping_add(2).wrapping_add(32).wrapping_sub(i5),
            5,
            i5,
        );
    }
}

/// `f175b[i]` — a `sprite_meta` short (the HUD layout table), widened to `i32` (R8).
fn sprite_meta_at(g: &Game, i: usize) -> i32 {
    g.canvas.sprite_meta[i] as i32
}

/// `f176c[sprite][4]` — sprite `sprite`'s frame-0 region HEIGHT (the caller guarantees
/// the frame is loaded via `load_sprite_frame_default`).
fn region_height(g: &Game, sprite: usize) -> i32 {
    g.canvas.sprite_regions[sprite].as_ref().unwrap()[4] as i32
}

/// `f176c[sprite][3]` — sprite `sprite`'s frame-0 region WIDTH.
fn region_width(g: &Game, sprite: usize) -> i32 {
    g.canvas.sprite_regions[sprite].as_ref().unwrap()[3] as i32
}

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

    let (cache_w, cache_h) = {
        let img = g
            .canvas
            .tile_buffer
            .as_ref()
            .expect("retail blit_tile_buffer dereferences an allocated tile buffer");
        (img.width(), img.height())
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
    let cache = g
        .canvas
        .tile_buffer
        .as_ref()
        .expect("blit_cache is called only after blit_tile_buffer resolves the cache");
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
/// All eight orientations are painted: each layer cell's blit goes through the
/// shared [`blit_tile_oriented`] (identity + the flip/rotate manipulations),
/// retiring the rotation half of the D38 boundary. Numeric shape `[irem, imul,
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
                            let i13 = if sm(g, s2, 4) == 5 {
                                g.world.map_category
                            } else {
                                0
                            }; // page column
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
/// `(i8, i9)`. All eight orientations (`b3` 0–7) are painted through the shared
/// [`blit_tile_oriented`] (the same switch as [`render_tile`], byte-for-byte
/// identical in the reference) — the rotation half retires the D38 boundary.
/// Numeric shape `[ineg, ineg, isub, isub, …swap…]` (the offsets + the rotation
/// dimension swap).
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
    // clipRect(i8, i9, …); drawImage(page, i8 + n17, i9 + n18, TOP|LEFT, manip).
    blit_tile_oriented(cgfx, page, i8, i9, i11, i12, tw, th, b3);
}

/// `c.a:(Graphics,ZZZI)V` — `paint_screen_chrome`. The shared decorative FRAME the
/// INVENTORY / character / settings / container screens render behind their content
/// (called by `paint_menu` for those menu ids). It clears to `F[3]`, draws the top/side
/// border sprites (`146`/`138`/`147`), the header sprite `n`, the bevelled outer panel
/// (`F[5]`/`F[6]`/`F[7]` lines + rects), the corner sprites, the inner content well, and
/// — for `bl` — the **gold panel**: the coin icon (`148`) and the decimal `"" + w[46]`
/// count (`player_state[46]`, the gold). This **retires the increment-27 `w[46]`
/// boundary**: the gold count now renders through the real `drawString` path over the
/// substitute face. For `bl2` (a scrollable content list) it draws the up/down scroll
/// arrows (`149`), the optional tab dividers (`160`, under `screen_tabs_visible` = `HG.d`),
/// and activates scroll region 2 ([`set_scroll_region_bounds`]).
///
/// - `bl`  — show the gold panel.
/// - `bl2` — the content well is a scrollable list (draw the scroll region + arrows).
/// - `bl3` — mirror the right-edge border sprite.
/// - `n`   — the header sprite id (`126` = the character screen).
///
/// The `bl2` sub-chrome draws the panel TITLE ([`paint_scroll_tab_header`],
/// `c.a(HG.f26d=info_title, 2, 2, graphics)` — ported, retires the D50 title boundary
/// in increment 39-B). For the character header (`n == 126`), `c.m(graphics)` is the
/// already-ported [`paint_health_bar`], not a distinct portrait painter: the overload
/// identity is fixed by the original descriptor and call body. **The formerly collapsed
/// decorative sub-chrome (D50) is retired too:** the character-screen item-slot
/// indicator (`if n==126 && … (HG.a==19||20)`) draws the `7×34` slot rect and invokes
/// the already-ported mana bar `c.a(graphics,30)`. The FRAME + gold + title + scroll
/// region + character bars all paint through this one owner.
#[allow(clippy::too_many_arguments)]
pub fn paint_screen_chrome(
    g: &mut Game,
    gfx: &mut Graphics,
    bl: bool,
    bl2: bool,
    bl3: bool,
    n: i32,
) {
    let ac = g.canvas.screen_width; // aC
    let l = g.canvas.screen_height; // l
    let b = |g: &Game, i: usize| g.canvas.sprite_meta[i] as i32; // b[i]
    let pal = |g: &Game, i: usize| g.canvas.color_palette[i]; // F[i]

    gfx.set_clip(0, 0, ac, l);
    let mut n6;
    let mut n7 = l;
    gfx.set_color(pal(g, 3)); // F[3]
    gfx.fill_rect(0, 0, ac, l);
    draw_sprite_frame(g, gfx, 0, n7, 146, 0); // c.a(0, n7, 146, 0)
    n6 = ac;
    draw_sprite_frame_t(g, gfx, n6, n7, 146, 0, 0, 2); // c.a(n6, n7, 146, 0, 0, 2)
    n7 = n7.wrapping_sub(b(g, 1607)); // n7 -= b[1607]
    draw_sprite_frame(g, gfx, 0, n7, 138, 0);
    n6 = b(g, 1518); // 0 + b[1518]
    draw_sprite_frame(g, gfx, n6, n7, n, 0); // header sprite `n`
    if n == 126 {
        paint_health_bar(g, gfx); // c.m(graphics)
    }
    gfx.set_color(pal(g, 8)); // F[8]
    n6 = n6.wrapping_add(b(g, 1386)); // n6 += b[1386]
    n7 = n7.wrapping_sub(b(g, 1387)); // n7 -= b[1387]
    gfx.fill_rect(n6, n7, ac.wrapping_sub(n6), l.wrapping_sub(n7));
    gfx.set_color(pal(g, 5)); // F[5]
    gfx.draw_line(n6, n7, ac, n7);
    gfx.set_color(pal(g, 6)); // F[6]
    gfx.draw_line(n6, n7 + 1, ac - 1, n7 + 1);
    gfx.draw_line(ac - 1, n7 + 1, ac - 1, l - 1);
    gfx.set_color(pal(g, 7)); // F[7]
    gfx.draw_line(n6, l - 1, ac - 2, l - 1);
    gfx.draw_line(ac - 2, n7 + 2, ac - 2, l - 1);
    if bl3 {
        n6 = ac;
        n7 = l;
        draw_sprite_frame_t(g, gfx, n6, n7, 146, 0, 0, 2);
    }
    n7 = l.wrapping_sub(b(g, 1607).wrapping_add(b(g, 1387))); // l - (b[1607] + b[1387])
    gfx.set_color(pal(g, 5)); // F[5]
    gfx.draw_rect(0, 0, ac - 2, n7 - 2);
    gfx.set_color(pal(g, 6)); // F[6]
    gfx.draw_rect(1, 1, ac - 2, n7 - 2);
    let mut n8 = java_div(b(g, 1617), b(g, 1622)).unwrap(); // b[1617] / b[1622]
    let mut n9 = java_div(b(g, 1618), b(g, 1623)).unwrap(); // b[1618] / b[1623]
    draw_sprite_frame(g, gfx, 0, 0, 147, 0);
    draw_sprite_frame(g, gfx, ac - n8, 0, 147, 1);
    draw_sprite_frame(g, gfx, 0, n7 - n9, 147, 2);
    draw_sprite_frame(g, gfx, ac - n8, n7 - n9, 147, 3);
    n6 = ishr(n8, 1); // n8 >> 1
    n7 = if bl { menu_header_height(g, false) } else { n9 }; // bl ? c.a(false) : n9
    n8 = ac.wrapping_sub(2 * n6);
    n9 = l.wrapping_sub(
        b(g, 1607)
            .wrapping_add(b(g, 1387))
            .wrapping_add(n9)
            .wrapping_add(n7),
    );
    if !bl2 {
        n9 -= 4;
    }
    gfx.set_color(pal(g, 8)); // F[8]
    gfx.fill_rect(n6, n7, n8, n9);
    if bl2 {
        gfx.set_color(pal(g, 3)); // F[3]
        gfx.fill_rect(
            g.shell.menu_layout_x,
            g.shell.menu_layout_y,
            g.shell.menu_layout_w - 1,
            g.shell.menu_layout_h,
        );
    }
    gfx.set_color(pal(g, 6)); // F[6]
    gfx.draw_rect(n6, n7, n8, n9);
    gfx.draw_rect(n6 + 1, n7 + 1, n8 - 1, n9 - 1);
    gfx.set_color(pal(g, 5)); // F[5]
    gfx.draw_rect(n6, n7, n8 - 1, n9 - 1);
    if bl2 {
        gfx.draw_rect(
            g.shell.menu_layout_x,
            g.shell.menu_layout_y,
            g.shell.menu_layout_w - 1,
            g.shell.menu_layout_h,
        );
    }
    let font = g.canvas.fonts[2].expect("fonts[2] loaded"); // a[2]
    let by = ((ishr(g.canvas.font_metrics[2], 16) & 0xFF) as i8) as i32; // (byte)(f[2]>>16 & 0xFF)
    if bl {
        gfx.set_font(font);
        let gold = format!("{}", g.canvas.player_state[46]); // "" + w[46]
        let n5 = font.string_width(&gold);
        n6 = ishr(ac - n5, 1) - 4 - b(g, 1628); // (aC - n5 >> 1) - 4 - b[1628]
        let s = b(g, 1629); // b[1629]
        let mut n4 = 4;
        let mut n3 = 3;
        if s > by {
            n3 = 3 + ishr(s - by, 1); // 3 + (s - by >> 1)
        } else {
            n4 = 4 + ishr(by - s, 1); // 4 + (by - s >> 1)
        }
        draw_sprite_frame(g, gfx, n6, n4, 148, 0); // the coin icon
        let dx = ((g.canvas.font_metrics[2] & 0xFF) as i8) as i32; // (byte)(f[2] & 0xFF)
        let dy = ((ishr(g.canvas.font_metrics[2], 8) & 0xFF) as i8) as i32; // (byte)(f[2]>>8 & 0xFF)
        gfx.draw_string(&gold, n6 + b(g, 1628) + 4 + dx, n3 + dy, 20);
    }
    let n5 = java_div(b(g, 1639), b(g, 1644)).unwrap(); // b[1639] / b[1644]
    let s = b(g, 1640); // b[1640]
    let n4 = ishr(g.shell.menu_layout_y - n7 - n5, 1) + 1; // (HG.A - n7 - n5 >> 1) + 1
    if bl2 {
        let n3 = g.shell.menu_scroll_baseline - g.shell.menu_layout_y; // HG.l - HG.A
        if n3 < 0 {
            draw_sprite_frame(
                g,
                gfx,
                ishr(ac, 1) - n5,
                g.shell.menu_layout_y + g.shell.menu_layout_h + 2,
                149,
                0,
            );
        }
        if n3 > g.shell.menu_layout_h - g.shell.menu_total_height {
            draw_sprite_frame(
                g,
                gfx,
                ishr(ac, 1),
                g.shell.menu_layout_y + g.shell.menu_layout_h + 2,
                149,
                1,
            );
        }
        if g.shell.screen_tabs_visible {
            // HG.d
            draw_sprite_frame(g, gfx, g.shell.menu_layout_x, n7 + n4, 160, 1);
            draw_sprite_frame(
                g,
                gfx,
                g.shell.menu_layout_x + g.shell.menu_layout_w - s,
                n7 + n4,
                160,
                0,
            );
        }
        let n2 = if g.shell.screen_tabs_visible {
            g.shell.menu_layout_x + n5 + 2
        } else {
            g.shell.menu_layout_x + 2
        };
        set_scroll_region_bounds(g, 2, n2, n7 + 1, ac.wrapping_sub(2 * n2), by + 6, 540);
        paint_scroll_tab_header(g, gfx); // c.a(HG.f26d /*info_title*/, 2, 2, graphics) — the panel title
    }
    if n == 126
        && g.shell.hud_overlay_active
        && !g.canvas.in_conversation
        && (g.shell.current_menu_id == 19 || g.shell.current_menu_id == 20)
    {
        gfx.set_clip(0, 0, ac, l);
        gfx.set_color(pal(g, 5));
        gfx.draw_rect(
            ac.wrapping_sub(region_width(g, 138))
                .wrapping_sub(region_width(g, 126))
                .wrapping_add(2)
                .wrapping_add(30)
                .wrapping_sub(2),
            l.wrapping_sub(region_height(g, 146))
                .wrapping_sub(region_height(g, 139))
                .wrapping_add(2)
                .wrapping_sub(1),
            7,
            34,
        );
        paint_mana_bar(g, gfx, 30); // c.a(graphics, 30)
    }
}

/// `c.a:(Ljava/lang/String;IILGraphics)V` — the collapsed-header TITLE render, the
/// `bl2` sub-chrome the CFR decompile renders as `c.a(HG.d, 2, 2, graphics)`. The R10
/// `HG.d` collision (the boolean tab flag vs the `String` title) resolves via jadx,
/// which reads `a(HG.f26d, 2, 2, graphics)`: `f26d` is [`info_title`](GameShell) (the
/// `HG.d:String`), NOT the `HG.d:Z` tab flag — so this draws the panel TITLE string in
/// scroll region 2 with font slot 2, the SAME text path [`crate::text::draw_text_line`]
/// (`c.a:(String,II,Graphics)V`) the pause overlay uses. It rides after
/// `paint_screen_chrome` activates region 2; the EXAMINE (menu 24) / inventory panels
/// resolve `info_title` and this paints it (retires the D50 title boundary,
/// increment 39-B). A null title draws nothing (empty string, faithful to the
/// region font-active guard).
fn paint_scroll_tab_header(g: &mut Game, gfx: &mut Graphics) {
    // c.a(HG.d /* = HG.f26d, the String info_title */, 2, 2, graphics).
    let title = g.shell.info_title.clone().unwrap_or_default();
    crate::text::draw_text_line(g, gfx, &title, 2, 2);
}

#[cfg(test)]
mod tests {
    //! Hermetic proofs (R3) for the increment-20 render port: the z-sort orders
    //! entities by depth, `render_entity` paints a sprite-path entity's frame (and
    //! does NOT when hidden or when a non-identity transform gates the blit), and
    //! `render_tile` paints the identity elevated tile (and gates the flip blits).
    //! Synthetic data only — no `_originals`; the private z-sort helpers are reached
    //! because these live in the module.

    use super::*;
    use crate::class_init_all;
    use crate::game::{EntitySource, Model};
    use gothic_me::Image;

    const GREEN: u32 = 0xFF00_FF00;
    const WHITE: u32 = 0xFFFF_FFFF; // Image::create_mutable's unpainted fill.

    fn green_sprite(w: i32, h: i32) -> Image {
        Image::from_argb(w, h, vec![GREEN; (w * h) as usize])
    }

    /// A minimal world with one decoded sprite (id `sprite`) available as a solid
    /// green `w×h` page + a single-frame region table, so the entity blit paints.
    fn world_with_sprite(sprite: i32, w: i32, h: i32) -> Game {
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.screen_width = 240;
        g.canvas.screen_height = 320;
        g.world.tile_w = 16;
        g.world.tile_h = 16;
        g.world.dim0 = 8;
        g.world.dim1 = 8;
        g.world.level_origin = 0;
        g.canvas.camera_x = 0;
        g.canvas.camera_y = 0;
        g.canvas.frame_counter = 0;

        let slots = 273usize;
        g.canvas.sprite_meta = vec![0i16; slots * 11];
        g.canvas.sprite_frames = vec![None; slots];
        g.canvas.sprite_regions = vec![None; slots];
        // Atlas grid: 1 col × 1 row so the frame src rect is the whole page.
        g.canvas.sprite_meta[(sprite * 11 + 5) as usize] = 1;
        g.canvas.sprite_meta[(sprite * 11 + 6) as usize] = 1;
        g.canvas.sprite_frames[sprite as usize] = Some(vec![Some(green_sprite(w, h))]);
        // Region row (stride 7): id, srcx, srcy, w, h, offx, offy.
        g.canvas.sprite_regions[sprite as usize] =
            Some(vec![sprite as i16, 0, 0, w as i16, h as i16, 0, 0]);
        g
    }

    fn install_solid_sprite(g: &mut Game, sprite: usize, frames: usize, w: i32, h: i32) {
        g.canvas.sprite_meta[sprite * 11 + 2] = frames as i16;
        g.canvas.sprite_meta[sprite * 11 + 5] = 1;
        g.canvas.sprite_meta[sprite * 11 + 6] = 1;
        g.canvas.sprite_frames[sprite] = Some(vec![Some(green_sprite(w, h))]);
        let mut regions = Vec::with_capacity(frames * 7);
        for _ in 0..frames {
            regions.extend_from_slice(&[sprite as i16, 0, 0, w as i16, h as i16, 0, 0]);
        }
        g.canvas.sprite_regions[sprite] = Some(regions);
    }

    fn count(img: &Image, c: u32) -> usize {
        img.pixels().iter().filter(|&&p| p == c).count()
    }

    /// A plain (flag-0) entity at tile `(0, y_tile)`; its depth key is
    /// `entity_point[1] = (y_tile << 12) + 2048`.
    fn plain_entity(y_tile: i32) -> Vec<i32> {
        let mut r = vec![0i32; 12];
        r[0] = y_tile << 16; // packed tile (x=0, y=y_tile)
        r[1] = -1;
        r[3] = 0;
        r
    }

    #[test]
    fn zsort_orders_entities_by_ascending_depth() {
        let mut g = Game::default();
        class_init_all(&mut g);
        // Five entities at tile-y 4,1,3,0,2 — inserted in that (unsorted) order.
        let ys = [4i32, 1, 3, 0, 2];
        g.canvas.placement_objects = ys.iter().map(|&y| plain_entity(y)).collect();
        g.world.entities = (0..ys.len())
            .map(|row| EntityRef {
                src: EntitySource::Object,
                row,
            })
            .collect();

        let mut head = -1i32;
        for n in 0..g.world.entities.len() as i32 {
            link_set(&mut g, n, -1); // the grid walk's link reset (sort-next = -1)
            if zsort_try_insert(&mut g, head, n, -1) {
                head = n;
            }
        }

        // Walk the sorted list; the depth keys must come out ascending.
        let mut order = Vec::new();
        let mut cur = head;
        while cur != -1 {
            let row = entity_row(&g, g.world.entities[cur as usize]).clone();
            order.push(entity_depth_key(&g, &row));
            cur = link_next(&g, cur);
        }
        let mut expected: Vec<i32> = ys.iter().map(|&y| (y << 12) + 2048).collect();
        expected.sort();
        assert_eq!(
            order, expected,
            "z-sort did not order the entities by ascending depth key"
        );
        assert_eq!(order.len(), ys.len(), "an entity was dropped from the list");
    }

    /// A creature/exit-class (`0x1000` → `def_w`) entity paints its sprite frame over
    /// the background; the hidden flag (`0x100000`) suppresses it (proven-red); and a
    /// horizontal facing transform (`col7 = 2`) now paints the MIRROR blit (the D38
    /// flip, ported in `draw_sprite`) — the render path reaches the ported mirror.
    /// The exact column reversal is pinned by `tests/sprite_flip.rs` (a solid frame
    /// can't reveal it here); ROTATION transforms remain gated.
    #[test]
    fn render_entity_paints_the_sprite_and_gates_hidden_and_flipped() {
        let sprite = 5i32;
        // descriptor[1] = sprite id (low) | 0 (high); col4 index 0 into def_w.
        let make = |col3: i32, col7: i32| -> (Game, EntityRef) {
            let mut g = world_with_sprite(sprite, 16, 16);
            let mut desc = vec![0i32; 6];
            desc[1] = sprite; // low = sprite id, high = 0 (identity frame word)
            desc[4] = 0; // depth bias
            g.canvas.def_w = vec![desc];
            let mut ent = vec![0i32; 12];
            ent[3] = col3;
            ent[4] = 0; // def_w index
            ent[0] = 5 | (7 << 16); // packed tile (5, 7) — mid-screen at cam (0,0)
            ent[7] = col7; // the blit transform (facing)
            ent[10] = 0; // anim disarmed (anim_advance is a no-op)
            g.canvas.placement_objects = vec![ent];
            let er = EntityRef {
                src: EntitySource::Object,
                row: 0,
            };
            (g, er)
        };

        // Identity facing (col7 = 0): the sprite paints green.
        let (mut g, er) = make(0x1000, 0);
        let mut fb = Image::create_mutable(240, 320);
        {
            let mut gfx = Graphics::new(&mut fb);
            render_entity(&mut g, &mut gfx, er, false);
        }
        let painted = count(&fb, GREEN);
        assert!(
            painted > 0,
            "the identity-facing entity painted no sprite pixels"
        );
        assert!(
            painted <= 16 * 16,
            "the entity painted {painted} pixels — more than its 16×16 frame"
        );

        // Hidden flag (0x100000): nothing paints (proven-red for the whole block).
        let (mut g, er) = make(0x1000 | 0x100000, 0);
        let mut hidden = Image::create_mutable(240, 320);
        {
            let mut gfx = Graphics::new(&mut hidden);
            render_entity(&mut g, &mut gfx, er, false);
        }
        assert_eq!(
            count(&hidden, GREEN),
            0,
            "a hidden (0x100000) entity must paint nothing"
        );
        assert_eq!(
            count(&hidden, WHITE),
            240 * 320,
            "the hidden frame must stay the unpainted background"
        );

        // Horizontal facing (col7 = 2): the mirror blit is now ported (D38), so the
        // flipped entity PAINTS its frame (mirrored about the anchor). A solid-green
        // frame can't reveal the column reversal — tests/sprite_flip.rs pins that
        // against an asymmetric atlas; this only proves the render path reaches the
        // ported flip and stays on-screen.
        let (mut g, er) = make(0x1000, 2);
        let mut flipped = Image::create_mutable(240, 320);
        {
            let mut gfx = Graphics::new(&mut flipped);
            render_entity(&mut g, &mut gfx, er, false);
        }
        let flip_painted = count(&flipped, GREEN);
        assert!(
            flip_painted > 0,
            "a horizontal-flip (col7 = 2) entity must now paint the mirror blit (D38)"
        );
        assert!(
            flip_painted <= 16 * 16,
            "the flipped entity painted {flip_painted} pixels — more than its 16×16 frame"
        );
    }

    #[test]
    fn render_entity_paints_both_endpoint_line_overlay_styles() {
        let paint = |style: i32, hidden: bool| {
            let mut g = Game::default();
            class_init_all(&mut g);
            g.world.tile_w = 16;
            g.canvas.camera_x = 0;
            g.canvas.camera_y = 0;
            g.canvas.color_palette = (0..9).map(|i| 0x010101 * (i + 1)).collect();

            let mut row = vec![0i32; 15];
            row[3] = 0x800 | if hidden { 0x100000 } else { 0 };
            row[4] = 4096; // first endpoint projects to (16, 48)
            row[5] = 3 * 4096;
            row[6] = 3 * 4096; // second endpoint projects to (48, 48)
            row[7] = 3 * 4096;
            row[8] = 4096 | (4096 << 16); // independently elevate both tops to y=32
            row[14] = style;
            g.canvas.placement_objects = vec![row];
            let er = EntityRef {
                src: EntitySource::Object,
                row: 0,
            };
            let mut fb = Image::create_mutable(64, 64);
            {
                let mut gfx = Graphics::new(&mut fb);
                render_entity(&mut g, &mut gfx, er, false);
            }
            fb
        };

        let tapered = paint(0, false);
        assert!(
            count(&tapered, 0xFF02_0202) > 0,
            "style 0 lost its base line"
        );
        assert!(
            count(&tapered, 0xFF01_0101) > 0,
            "style 0 lost its elevated line"
        );
        assert!(
            count(&tapered, 0xFF03_0303) > 0,
            "style 0 lost its tapered tip"
        );
        assert!(
            count(&tapered, 0xFF04_0404) > 0,
            "style 0 lost its tapered tail"
        );

        let doubled = paint(1, false);
        assert!(
            count(&doubled, 0xFF09_0909) > 0,
            "style 1 lost its base line"
        );
        assert!(
            count(&doubled, 0xFF08_0808) > 32,
            "style 1 did not double its top line"
        );

        let hidden = paint(0, true);
        assert_eq!(
            count(&hidden, WHITE),
            64 * 64,
            "hidden entities must skip overlays"
        );
    }

    #[test]
    fn effect_overlay_dispatch_paints_all_eight_live_kinds() {
        let make_game = || {
            let mut g = world_with_sprite(173, 3, 3);
            install_solid_sprite(&mut g, 173, 4, 3, 3);
            install_solid_sprite(&mut g, 174, 24, 3, 3);
            install_solid_sprite(&mut g, 178, 1, 3, 3);
            install_solid_sprite(&mut g, 182, 16, 3, 3);
            install_solid_sprite(&mut g, 183, 17, 3, 3);
            install_solid_sprite(&mut g, 184, 1, 3, 3);
            g.canvas.effect_particles = vec![vec![0i16; 60]];
            g
        };

        let paint = |kind: i32, dwell: i32| {
            let mut g = make_game();
            let mut row = vec![0i32; 13];
            row[2] = 0; // particle-table slot 0 in the high short
            row[4] = 10 << 12;
            row[5] = 12 << 12;
            row[6] = 1 << 12;
            row[7] = 1 << 11;
            row[10] = dwell;
            row[11] = kind;
            let mut fb = Image::create_mutable(240, 320);
            {
                let mut gfx = Graphics::new(&mut fb);
                paint_entity_overlay(&mut g, &mut gfx, &row);
            }
            fb.pixels().iter().filter(|&&p| p != WHITE).count()
        };

        for (kind, dwell) in [
            (4, 14),
            (6, 23),
            (8, 15),
            (9, 24),
            (10, 40),
            (11, 20),
            (13, 20),
            (14, 20),
        ] {
            assert!(
                paint(kind, dwell) > 0,
                "effect kind {kind} painted no pixels"
            );
        }
        assert_eq!(paint(12, 20), 0, "an unknown effect kind must be ignored");
    }

    #[test]
    fn render_entity_routes_effect_arena_rows_only_in_the_main_visible_pass() {
        let paint = |hidden: bool, behind: bool| {
            let mut g = world_with_sprite(178, 3, 3);
            let mut row = vec![0i32; 13];
            row[3] = 0x40000 | if hidden { 0x100000 } else { 0 };
            row[4] = 10 << 12;
            row[5] = 12 << 12;
            row[6] = 1 << 12;
            row[10] = 20;
            row[11] = 11;
            g.canvas.table_o = vec![row];
            let er = EntityRef {
                src: EntitySource::TableO,
                row: 0,
            };
            g.world.entities = vec![er];
            let mut fb = Image::create_mutable(240, 320);
            {
                let mut gfx = Graphics::new(&mut fb);
                render_entity(&mut g, &mut gfx, er, behind);
            }
            count(&fb, GREEN)
        };

        assert!(paint(false, false) > 0, "the main pass lost the effect row");
        assert_eq!(paint(false, true), 0, "the behind pass painted an effect");
        assert_eq!(paint(true, false), 0, "a hidden effect row painted");
    }

    #[test]
    fn render_entity_paints_all_three_phase_two_flying_spell_shears() {
        let paint = |name: i32, phase: i32, targeted: bool, behind: bool| {
            let mut g = world_with_sprite(173, 3, 3);
            install_solid_sprite(&mut g, 173, 4, 3, 3);
            install_solid_sprite(&mut g, 180, 4, 3, 3);
            install_solid_sprite(&mut g, 181, 4, 3, 3);
            g.canvas.def_u = vec![vec![name]];
            g.canvas.spell_targets = vec![None];

            let mut row = vec![0i32; 13];
            row[2] = 0; // spell slot 0 in the high short
            row[3] = 0x4000;
            row[4] = 10 << 12;
            row[5] = 12 << 12;
            row[6] = phase << 16; // definition 0 in low byte, phase in byte 2
            row[9] = 12 << 12;
            row[10] = 9 << 12;
            g.canvas.table_v = vec![row];
            let spell = EntityRef {
                src: EntitySource::TableV,
                row: 0,
            };

            if targeted {
                let mut target = vec![0i32; 12];
                target[3] = 8;
                target[4] = 8 << 12;
                target[5] = 10 << 12;
                g.canvas.placement_objects = vec![target];
                g.canvas.spell_targets[0] = Some(EntityRef {
                    src: EntitySource::Object,
                    row: 0,
                });
            }

            let mut fb = Image::create_mutable(240, 320);
            {
                let mut gfx = Graphics::new(&mut fb);
                render_entity(&mut g, &mut gfx, spell, behind);
            }
            count(&fb, GREEN)
        };

        for name in [448, 452, 458] {
            assert!(
                paint(name, 2, false, false) > 0,
                "flying-spell visual {name} painted no pixels"
            );
        }
        assert!(
            paint(452, 2, true, false) > 0,
            "the live-target direction branch painted no pixels"
        );
        assert_eq!(paint(452, 1, false, false), 0, "phase one painted early");
        assert_eq!(
            paint(450, 2, false, false),
            0,
            "an unrelated visual painted"
        );
        assert_eq!(
            paint(452, 2, false, true),
            0,
            "the behind pass painted a spell"
        );
    }

    /// `render_tile` paints the identity elevated tile (`by2 == 0`) AND every
    /// flip/rotate orientation (`by2` 1–7) — the D38/D23 tile boundary is retired.
    #[test]
    fn render_tile_paints_all_orientations() {
        let sprite = 5i32;
        // level_origin high word = sprite id, so layer 1 draws sprite 5.
        let mut g = world_with_sprite(sprite, 16, 16);
        g.world.level_origin = (sprite << 16) | sprite;
        // A 2×2 map; the raised cell at (1,1), layer 1: tile index 0 (by = 0 ≥ 0).
        g.world.tile_map = vec![vec![0i32; 2]; 2];

        // Identity (by2 = 0): the elevated tile paints.
        g.world.tile_map[1][1] = 0; // layer-1 byte = 0, orientation nibble = 0
        let mut fb = Image::create_mutable(240, 320);
        {
            let mut gfx = Graphics::new(&mut fb);
            render_tile(&g, &mut gfx, 1, 1, 1);
        }
        assert!(
            count(&fb, GREEN) > 0,
            "the identity elevated tile painted nothing"
        );

        let id_px = count(&fb, GREEN);

        // Every non-identity orientation (nibble 1–7 in the layer-1 high nibble,
        // bits 24–27) now PAINTS (D38 retired). The page is a solid-green square,
        // so a flip/rotation covers the same cell — assert each paints the identity
        // area. (The exact per-pixel transpose/mirror is gated on an ASYMMETRIC
        // atlas in tests/sprite_flip.rs; here we prove the tile path reaches it.)
        for orient in 1..=7 {
            g.world.tile_map[1][1] = orient << 24;
            let mut fbn = Image::create_mutable(240, 320);
            {
                let mut gfx = Graphics::new(&mut fbn);
                render_tile(&g, &mut gfx, 1, 1, 1);
            }
            assert_eq!(
                count(&fbn, GREEN),
                id_px,
                "elevated tile orientation {orient} must now paint (D38 retired)"
            );
        }
    }

    /// The inventory/character screen CHROME paints its frame and — retiring the
    /// increment-27 `w[46]` boundary — the gold count. R3: more gold digits paint
    /// strictly more ink (the count is load-bearing on `player_state[46]`), and the
    /// frame is non-blank. Hermetic (a substitute face + synthetic sprite metrics).
    #[test]
    fn info_plate_action_bar_paints_only_while_an_interaction_is_offered() {
        use gothic_me::Image;
        const PLATE_INK: u32 = 0xFF00_37AF; // color_palette[8], stored opaque

        fn paint(hud_action_id: i32) -> usize {
            let mut g = Game::default();
            class_init_all(&mut g);
            g.canvas.screen_width = 176;
            g.canvas.screen_height = 208;
            g.canvas.color_palette = (0..24).map(|i| 0x10 * (i + 1)).collect();
            g.canvas.color_palette[8] = 0x0037AF; // the header-plate fill
            g.canvas.sprite_meta = vec![0i16; 1700];
            g.canvas.fonts = vec![None, None, Some(gothic_me::Font::get_default_font())];
            g.canvas.font_metrics = vec![0, 0, 0];
            g.canvas.hud_action_id = hud_action_id;
            let mut img = Image::create_mutable(176, 208);
            {
                let mut gfx = Graphics::new(&mut img);
                paint_info_plate(&mut g, &mut gfx);
            }
            let mut ink = 0usize;
            for y in 0..208 {
                for x in 0..176 {
                    if img.get(x, y) == Some(PLATE_INK) {
                        ink += 1;
                    }
                }
            }
            ink
        }

        // An offered interaction (Q = 0, "Take"): the action-name plate fills with
        // color_palette[8] across the bar width (the 315+Q text is empty on a bare
        // game, but the plate rectangle itself is the retail paint).
        assert!(
            paint(0) > 100,
            "the action-name plate paints while an interaction is offered"
        );
        // Dormant (Q = -1, the init value): the arm returns before any bar paint.
        assert_eq!(paint(-1), 0, "no action bar without an offered interaction");
        // The quickslot modal suppresses the bar even with an offered action.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.screen_width = 176;
        g.canvas.screen_height = 208;
        g.canvas.color_palette = (0..24).map(|i| 0x10 * (i + 1)).collect();
        g.canvas.color_palette[8] = 0x0037AF;
        g.canvas.sprite_meta = vec![0i16; 1700];
        g.canvas.fonts = vec![None, None, Some(gothic_me::Font::get_default_font())];
        g.canvas.font_metrics = vec![0, 0, 0];
        g.canvas.hud_action_id = 0;
        g.canvas.quickslot_use_open = true;
        let mut img = gothic_me::Image::create_mutable(176, 208);
        {
            let mut gfx = Graphics::new(&mut img);
            paint_info_plate(&mut g, &mut gfx);
        }
        let mut ink = 0usize;
        for y in 0..208 {
            for x in 0..176 {
                if img.get(x, y) == Some(PLATE_INK) {
                    ink += 1;
                }
            }
        }
        assert_eq!(ink, 0, "the quickslot modal suppresses the action bar");
    }

    #[test]
    fn screen_chrome_paints_the_frame_and_the_gold_count() {
        use gothic_me::Image;
        // The F[5] gold-digit / frame colour, stored opaque.
        const GOLD_INK: u32 = 0xFF00_FF00;
        const BG: u32 = 0xFF11_1111; // the F[3] fill

        fn paint_gold(gold: i32) -> (usize, usize) {
            let mut g = Game::default();
            class_init_all(&mut g);
            g.canvas.screen_width = 176;
            g.canvas.screen_height = 208;
            g.canvas.color_palette = (0..24).map(|i| 0x10 * (i + 1)).collect();
            g.canvas.color_palette[3] = 0x11_1111; // background fill
            g.canvas.color_palette[5] = 0x00FF00; // frame + gold digits
            g.canvas.sprite_meta = vec![0i16; 1700];
            g.canvas.sprite_meta[1622] = 1; // nonzero division denominators
            g.canvas.sprite_meta[1623] = 1;
            g.canvas.sprite_meta[1644] = 1;
            g.canvas.fonts = vec![None, None, Some(gothic_me::Font::get_default_font())];
            g.canvas.font_metrics = vec![0, 0, 0];
            g.canvas.player_state = vec![0i32; 55];
            g.canvas.player_state[46] = gold;
            let mut img = Image::create_mutable(176, 208);
            {
                let mut gfx = Graphics::new(&mut img);
                // bl = gold panel; bl2 = false (no scroll region); n = 0 (no portrait).
                paint_screen_chrome(&mut g, &mut gfx, true, false, false, 0);
            }
            let (mut ink, mut nonbg) = (0usize, 0usize);
            for y in 0..208 {
                for x in 0..176 {
                    if let Some(p) = img.get(x, y) {
                        if p == GOLD_INK {
                            ink += 1;
                        }
                        if p != BG {
                            nonbg += 1;
                        }
                    }
                }
            }
            (ink, nonbg)
        }

        let (few, nonbg) = paint_gold(8); // one digit
        let (many, _) = paint_gold(88_888_888); // eight digits
        assert!(nonbg > 0, "the chrome frame painted a non-blank screen");
        assert!(few > 0, "the frame + one gold digit painted F[5] ink");
        assert!(
            many > few,
            "more gold digits paint strictly more ink (w[46] renders) — R3: {many} !> {few}"
        );
    }

    #[test]
    fn character_screen_chrome_paints_the_portrait_adjacent_health_bar() {
        const HEALTH_RED: u32 = 0xFFFF_0000;

        fn paint(header_sprite: i32) -> usize {
            let mut g = Game::default();
            class_init_all(&mut g);
            g.canvas.screen_width = 176;
            g.canvas.screen_height = 208;
            g.canvas.color_palette = (0..24).map(|i| 0x10 * (i + 1)).collect();
            g.canvas.sprite_meta = vec![0i16; 2000];
            g.canvas.sprite_meta[1518] = 50; // keep the content fill right of x=33
            g.canvas.sprite_meta[1607] = 80;
            g.canvas.sprite_meta[1617] = 100;
            g.canvas.sprite_meta[1618] = 20;
            g.canvas.sprite_meta[1622] = 1;
            g.canvas.sprite_meta[1623] = 1;
            g.canvas.sprite_meta[1644] = 1;
            g.canvas.fonts = vec![None, None, Some(gothic_me::Font::get_default_font())];
            g.canvas.font_metrics = vec![0, 0, 0];
            g.canvas.sprite_frames = vec![None; 273];
            g.canvas.sprite_regions = vec![None; 273];
            g.canvas.player_state = vec![0i32; 55];
            g.canvas.player_state[12] = 32 | (32 << 16); // current/max HP

            // c.m reads frame heights from sprites 146 and 139 after loading them.
            // Forty-pixel synthetic tracks put the 32-pixel bar visibly on-screen.
            for sprite in [146usize, 139usize] {
                g.canvas.sprite_frames[sprite] =
                    Some(vec![Some(Image::from_argb(1, 40, vec![0xFF00_00FF; 40]))]);
                g.canvas.sprite_regions[sprite] = Some(vec![sprite as i16, 0, 0, 1, 40, 0, 0]);
            }

            let mut img = Image::create_mutable(176, 208);
            {
                let mut gfx = Graphics::new(&mut img);
                paint_screen_chrome(&mut g, &mut gfx, false, false, false, header_sprite);
            }
            count(&img, HEALTH_RED)
        }

        assert_eq!(
            paint(126),
            5 * 32,
            "the character header must call c.m(Graphics), the matched HP bar"
        );
        assert_eq!(
            paint(0),
            0,
            "the c.m(Graphics) call is gated on the character header id"
        );
    }

    #[test]
    fn active_character_menu_paints_the_item_slot_and_shifted_mana_bar() {
        const MANA_BLUE: u32 = 0xFF80_80FF;

        fn paint(menu: i16) -> usize {
            let mut g = Game::default();
            class_init_all(&mut g);
            g.canvas.screen_width = 176;
            g.canvas.screen_height = 208;
            g.canvas.color_palette = (0..24).map(|i| 0x10 * (i + 1)).collect();
            g.canvas.sprite_meta = vec![0i16; 2000];
            g.canvas.sprite_meta[1518] = 50;
            g.canvas.sprite_meta[1607] = 80;
            g.canvas.sprite_meta[1617] = 100;
            g.canvas.sprite_meta[1618] = 20;
            g.canvas.sprite_meta[1622] = 1;
            g.canvas.sprite_meta[1623] = 1;
            g.canvas.sprite_meta[1644] = 1;
            g.canvas.fonts = vec![None, None, Some(gothic_me::Font::get_default_font())];
            g.canvas.font_metrics = vec![0, 0, 0];
            g.canvas.sprite_frames = vec![None; 273];
            g.canvas.sprite_regions = vec![None; 273];
            g.canvas.player_state = vec![0i32; 55];
            g.canvas.player_state[12] = 32 | (32 << 16);
            g.canvas.player_state[13] = 32 | (32 << 16);
            g.shell.hud_overlay_active = true;
            g.shell.current_menu_id = menu;

            for (sprite, width, height) in [
                (138usize, 50, 1),
                (126usize, 50, 1),
                (146usize, 1, 40),
                (139usize, 1, 40),
            ] {
                g.canvas.sprite_frames[sprite] = Some(vec![Some(Image::from_argb(
                    width,
                    height,
                    vec![0xFF00_00FF; (width * height) as usize],
                ))]);
                g.canvas.sprite_regions[sprite] =
                    Some(vec![sprite as i16, 0, 0, width as i16, height as i16, 0, 0]);
            }

            let mut img = Image::create_mutable(176, 208);
            {
                let mut gfx = Graphics::new(&mut img);
                paint_screen_chrome(&mut g, &mut gfx, false, false, false, 126);
            }
            count(&img, MANA_BLUE)
        }

        assert_eq!(
            paint(19),
            5 * 32,
            "menu 19 must invoke c.a(Graphics,30), the shifted mana bar"
        );
        assert_eq!(
            paint(18),
            0,
            "the character item-slot/mana tail is limited to menus 19 and 20"
        );
    }

    /// The interaction MARKER (`c.o`, `hud_target_marker`) draws sprite 137 over the
    /// probed object when the probe key `pick_object_kind` (`c.b`, jadx `f148b`) is
    /// `>= 0`, in frame `pick_object_style` (`V`) — closing inc-38-B's write-only probe
    /// key (R7). R3: a probed target paints a real, LOCATED indicator; the negative
    /// control (`pick_object_kind = -1`, the `<clinit>` dormant value) paints nothing.
    #[test]
    fn interaction_marker_draws_from_the_probe_key_and_is_dormant_at_minus_one() {
        // A probed object (flag 0x100 -> def_r) at tile (5, 7), mid-screen at cam (0,0);
        // sprite 137 is a solid-green page so the marker blit is visible and countable.
        fn paint_marker(kind: i32) -> Image {
            let mut g = world_with_sprite(137, 16, 16);
            // def_r[0]: descriptor[1] = 0 -> sprite-anchor row 0 in sprite_meta (n = 5).
            g.canvas.def_r = vec![vec![0i32; 6]];
            let mut ent = vec![0i32; 12];
            ent[3] = 0x100; // object -> def_r
            ent[4] = 0; // def_r index
            ent[0] = 5 | (7 << 16); // packed tile (5, 7)
            ent[5] = 0; // no col-5 anchor offset
            g.canvas.placement_objects = vec![ent];
            g.world.entities = vec![EntityRef {
                src: EntitySource::Object,
                row: 0,
            }];
            g.canvas.interaction_target_id = 0; // ai
            g.canvas.pick_object_kind = kind; // b (>= 0 active, -1 dormant)
            g.canvas.pick_object_style = 0; // V -> frame 0
            let mut fb = Image::create_mutable(240, 320);
            {
                let mut gfx = Graphics::new(&mut fb);
                hud_target_marker(&mut g, &mut gfx);
            }
            fb
        }

        // Active probe (kind 0): the sprite-137 marker paints a located indicator.
        let fb = paint_marker(0);
        let active = count(&fb, GREEN);
        assert!(
            active > 0,
            "the interaction marker painted no sprite-137 pixels"
        );
        assert!(
            active <= 16 * 16,
            "the marker painted {active} pixels — more than its 16x16 frame"
        );
        // LOCATED: the green pixels form a compact on-screen cluster (a 16x16 sprite),
        // distinct from the background — not scattered across the frame.
        let (mut minx, mut miny, mut maxx, mut maxy) = (i32::MAX, i32::MAX, 0i32, 0i32);
        for y in 0..320 {
            for x in 0..240 {
                if fb.get(x, y) == Some(GREEN) {
                    minx = minx.min(x);
                    miny = miny.min(y);
                    maxx = maxx.max(x);
                    maxy = maxy.max(y);
                }
            }
        }
        assert!(
            (maxx - minx) < 16 && (maxy - miny) < 16,
            "the marker pixels are not a compact 16x16 indicator ({minx}..{maxx}, {miny}..{maxy})"
        );
        assert!(
            minx >= 0 && maxx < 240 && miny >= 0 && maxy < 320,
            "the marker painted off-screen ({minx}..{maxx}, {miny}..{maxy})"
        );

        // NEGATIVE CONTROL (R3 RED): a dormant probe key (-1) paints nothing.
        assert_eq!(
            count(&paint_marker(-1), GREEN),
            0,
            "a dormant probe (pick_object_kind = -1) must paint no marker"
        );
    }

    #[test]
    fn combat_target_reticle_paints_all_four_mascot_bounds_corners() {
        fn paint(target: i32) -> Image {
            let mut g = world_with_sprite(151, 16, 16);
            let mut per_part: Vec<Vec<i16>> = vec![Vec::new(); 17];
            per_part[4] = vec![0, 0, 40, 40];
            g.canvas.models[0] = Some(Model {
                anchors: vec![vec![per_part]],
                ..Model::default()
            });
            let mut entity = vec![0i32; 12];
            entity[3] = 4;
            entity[4] = 5 << 12;
            entity[5] = 7 << 12;
            entity[6] = 0; // part 0 remaps to anchor part 4 under the `true` read
            entity[7] = 0; // model slot 0, run 0
            entity[8] = 0; // frame 0, state 0
            g.canvas.placement_objects = vec![entity];
            g.world.entities = vec![EntityRef {
                src: EntitySource::Object,
                row: 0,
            }];
            g.canvas.combat_target = target;
            g.canvas.has_combat_target = false;

            let mut fb = Image::create_mutable(240, 320);
            {
                let mut gfx = Graphics::new(&mut fb);
                hud_target_reticle(&mut g, &mut gfx);
            }
            fb
        }

        assert_eq!(
            count(&paint(0), GREEN),
            4 * 16 * 16,
            "the four transformed sprite-151 brackets must paint at the target bounds"
        );
        assert_eq!(
            count(&paint(-1), GREEN),
            0,
            "the -1 combat-target sentinel keeps the reticle dormant"
        );
    }

    #[test]
    fn interaction_prompt_paints_its_bevel_and_load_bearing_tooltip() {
        fn paint(kind: i32, tooltip: &str) -> Image {
            let mut g = Game::default();
            class_init_all(&mut g);
            g.canvas.screen_width = 240;
            g.canvas.screen_height = 320;
            g.canvas.pick_object_kind = kind;
            g.canvas.tooltip_text = Some(tooltip.to_string());
            g.canvas.sprite_meta = vec![0i16; 1700];
            g.canvas.sprite_meta[1518] = 20;
            g.canvas.sprite_meta[1386] = 10;
            g.canvas.sprite_meta[1387] = 20;
            g.canvas.sprite_meta[1607] = 30;
            g.canvas.font_metrics = vec![0, 8 << 16];
            g.canvas.fonts = vec![None, Some(gothic_me::Font::get_default_font())];
            g.canvas.color_palette = (0..9).map(|i| 0x10101 * (i + 1)).collect();
            set_scroll_region_bounds(&mut g, 6, 39, 281, 161, 17, 532);

            let mut fb = Image::create_mutable(240, 320);
            {
                let mut gfx = Graphics::new(&mut fb);
                hud_interaction_prompt(&mut g, &mut gfx);
            }
            fb
        }

        let text = paint(0, "USE");
        let spaces = paint(0, "   ");
        let empty = paint(0, "");
        let dormant = paint(-1, "USE");
        assert!(
            count(&text, WHITE) < (240 * 320) as usize,
            "an active prompt must paint its bevel panel"
        );
        assert!(
            text.pixels()
                .iter()
                .zip(spaces.pixels())
                .any(|(a, b)| a != b),
            "replacing the tooltip with spaces must remove load-bearing glyph pixels"
        );
        assert_eq!(count(&empty, WHITE), (240 * 320) as usize);
        assert_eq!(count(&dormant, WHITE), (240 * 320) as usize);
    }

    #[test]
    #[should_panic(expected = "an active interaction probe has a tooltip String")]
    fn interaction_prompt_with_active_probe_preserves_retail_null_failure() {
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.pick_object_kind = 0;
        g.canvas.tooltip_text = None;
        let mut fb = Image::create_mutable(1, 1);
        let mut gfx = Graphics::new(&mut fb);
        hud_interaction_prompt(&mut g, &mut gfx);
    }

    #[test]
    fn status_bars_paint_the_weapon_icon_without_force_loading_the_frame_cap() {
        let mut g = world_with_sprite(140, 16, 16);
        g.canvas.player_state = vec![0i32; 55];
        g.canvas.player_state[42] = 0;
        g.canvas.player_state[45] = -1;
        g.canvas.inventory = vec![Vec::new(); 6];
        g.canvas.inventory[0] = vec![vec![0i32; 12]];
        g.canvas.inventory[0][0][4] = 0;
        g.canvas.def_e = vec![vec![0i32; 16]];
        g.canvas.def_e[0][15] = 0; // weapon class 0 -> sprite 140
        g.canvas.sprite_meta[1518] = 16;
        g.canvas.sprite_meta[1607] = 16;

        let mut fb = Image::create_mutable(240, 320);
        {
            let mut gfx = Graphics::new(&mut fb);
            paint_status_bars(&mut g, &mut gfx, 2);
        }
        assert_eq!(
            count(&fb, GREEN),
            16 * 16,
            "the class-0 weapon icon must paint in the right status panel"
        );
        assert_eq!(
            g.canvas.sprite_meta[146 * 11 + 9] & 1,
            0,
            "retail draws the frame-146 cap without force-loading it at this call site"
        );
    }

    #[test]
    fn status_bars_use_the_fist_icon_when_no_weapon_or_spell_is_equipped() {
        let mut g = world_with_sprite(139, 16, 16);
        g.canvas.player_state = vec![0i32; 55];
        g.canvas.player_state[42] = -1; // no equipped weapon
        g.canvas.player_state[45] = -1; // no equipped spell override
        g.canvas.inventory = vec![Vec::new(); 6];
        g.canvas.sprite_meta[1518] = 16;
        g.canvas.sprite_meta[1607] = 16;

        let mut fb = Image::create_mutable(240, 320);
        {
            let mut gfx = Graphics::new(&mut fb);
            paint_status_bars(&mut g, &mut gfx, 2);
        }
        assert_eq!(
            count(&fb, GREEN),
            16 * 16,
            "the unarmed right status panel must draw retail sprite 139 (fist)"
        );
    }

    /// The EXAMINE/inventory panel TITLE chrome (`paint_scroll_tab_header`,
    /// `c.a(HG.f26d, 2, 2, graphics)`) draws `info_title` (`f26d`) into scroll region 2
    /// with font 2 — the reader the D50 collapse left write-only. R3: a set title paints
    /// ink and a LONGER one paints strictly more; the negative control (title cleared)
    /// paints nothing (the frame is unchanged from the no-title state).
    #[test]
    fn examine_title_chrome_is_load_bearing_on_info_title() {
        fn paint_title(title: Option<&str>) -> usize {
            let mut g = Game::default();
            class_init_all(&mut g);
            g.canvas.screen_width = 240;
            g.canvas.screen_height = 320;
            g.canvas.fonts = vec![None, None, Some(gothic_me::Font::get_default_font())];
            g.canvas.font_metrics = vec![0, 0, 0];
            g.shell.info_title = title.map(|s| s.to_string());
            // Activate region 2 the way paint_screen_chrome's bl2 sub-chrome does
            // (x, y, w, h, flags 540); the region fits both titles (no marquee).
            set_scroll_region_bounds(&mut g, 2, 4, 4, 200, 40, 540);
            let mut img = Image::create_mutable(240, 320);
            {
                let mut gfx = Graphics::new(&mut img);
                paint_scroll_tab_header(&mut g, &mut gfx);
            }
            // The unpainted page is white; any title ink is non-white.
            img.pixels().iter().filter(|&&p| p != WHITE).count()
        }

        let with = paint_title(Some("EXAMINE ITEM"));
        let longer = paint_title(Some("EXAMINE ITEM WITH A LONGER NAME"));
        let cleared = paint_title(None);

        assert!(
            with > 0,
            "the panel title painted no ink (info_title unread)"
        );
        assert!(
            longer > with,
            "a longer title must paint strictly more ink (load-bearing on info_title) — R3: {longer} !> {with}"
        );
        // NEGATIVE CONTROL (R3 RED): a cleared title paints nothing — the frame is
        // identical to the pre-port collapsed no-op.
        assert_eq!(
            cleared, 0,
            "a cleared info_title must paint no title glyphs (negative control)"
        );
    }

    #[test]
    fn gameplay_hud_bottom_caps_draw_without_force_loading_136() {
        // G-180: paint_gameplay_hud (c.c) draws the two sprite-136 bottom caps
        // UNCONDITIONALLY — the bytecode carries no load_sprite_frame_default(136)
        // call. The port had wrapped them in `if load_sprite_frame_default(g, 136)`,
        // a G-43-class guard that also force-LOADS 136 every HUD frame (a side effect
        // retail never performs here). Faithful behaviour: draw directly; draw_sprite
        // safely no-ops an unloaded sprite. Regression: with sprite 136 unloaded, the
        // HUD must not allocate/attempt-load sprite_frames[136].
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.screen_width = 176;
        g.canvas.screen_height = 208;
        g.canvas.color_palette = (0..24).map(|i| 0x10 * (i + 1)).collect();
        g.canvas.sprite_meta = vec![0i16; 2200];
        g.canvas.sprite_regions = vec![None; 200];
        g.canvas.sprite_frames = vec![None; 200];
        g.canvas.player_state = vec![0i32; 64];
        // This synthetic state bypasses retail's reset, which installs -1 for
        // both equipped slots before the HUD can inspect them.
        g.canvas.player_state[42] = -1;
        g.canvas.player_state[45] = -1;
        g.canvas.combat_target = -1; // the else arm (hud_interaction_prompt, a safe no-op)
        let mut img = Image::create_mutable(176, 208);
        {
            let mut gfx = Graphics::new(&mut img);
            paint_gameplay_hud(&mut g, &mut gfx);
        }
        assert!(
            g.canvas.sprite_frames[136].is_none(),
            "paint_gameplay_hud must not force-load sprite 136 — the bottom caps draw \
             unconditionally and draw_sprite no-ops an unloaded sprite (G-180)"
        );
    }

    #[test]
    #[should_panic(expected = "retail blit_tile_buffer dereferences an allocated tile buffer")]
    fn blit_tile_buffer_without_its_allocated_cache_reaches_the_retail_null_failure() {
        let mut g = Game::default();
        class_init_all(&mut g);
        g.world.tile_w = 16;
        g.world.tile_h = 16;
        g.canvas.cache_cols = 2;
        g.canvas.cache_rows = 2;
        g.canvas.cache_col_origin = 0;
        g.canvas.cache_row_origin = 0;
        g.canvas.cache_dirty_full = false;
        g.canvas.tile_buffer = None;
        let mut image = Image::create_mutable(32, 32);
        let mut gfx = Graphics::new(&mut image);
        blit_tile_buffer(&mut g, &mut gfx);
    }

    #[test]
    fn world_render_guard_suppresses_conversation_but_not_lockpick() {
        let mut g = Game::default();
        g.shell.hud_overlay_active = false;
        g.shell.menu_flags = 0;

        g.canvas.lockpick_open = true;
        g.canvas.in_conversation = false;
        assert!(
            world_render_guard(&g),
            "retail keeps painting the world behind the lockpick overlay"
        );

        g.canvas.lockpick_open = false;
        g.canvas.in_conversation = true;
        assert!(
            !world_render_guard(&g),
            "retail suppresses the world pass while a conversation is open"
        );
    }
}
