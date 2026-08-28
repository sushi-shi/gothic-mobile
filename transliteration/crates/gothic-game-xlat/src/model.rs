//! `c` (GameCanvas) — the COMPOSED-CHARACTER MODEL: the paper-doll figure the
//! player (`0x10`) and creatures/NPCs (`0x20`) render as, layered over the world
//! by [`crate::world_paint::render_entity`]'s tail.
//!
//! Implementation #1: strict transliteration (docs/TRANSLITERATION.md) — provably
//! the same program as the recovered Java, NOT idiomatic Rust; do not refactor.
//!
//! ## What this increment (21) draws and what is a boundary
//! - **The composed figure (`c.d:([I,Graphics)V`, `render_model`):** ported. A
//!   character is up to four layered sprite parts drawn from the decoded `.mdl`
//!   model ([`Model`]): the attach table names each part's sprite, the frame-meta
//!   table maps it through the per-part animation channels (`m91c`/`m92b`/`g`), and
//!   the region table gives the sub-rectangle + anchor for the blit. Only the
//!   **identity** part orientation (`b4 >= 0`) is painted; the mirrored orientation
//!   (`b4 < 0`, Nokia `DirectGraphics` manipulation `8192` = `FLIP_HORIZONTAL`) is
//!   the same reference-gated flip family as the tile/sprite blits (R10/D23/D38) —
//!   omitted, not guessed.
//! - **The walk animation (`c.f:([II)V`, `m95f`, [`set_anim`]):** ported. It writes
//!   the model part index (`col6` low) gated on the MODEL flag (`col3 & 4`),
//!   consumed by `render_model`, so a moving character animates. This is the
//!   MODEL animation state, separate from the SPRITE-path `col10` stepper
//!   (`anim_advance`/`c.g`) wired in increment 20.
//! - **The per-entity model position (`col4`/`col5`):** the fixed-point world
//!   point `render_model` projects (`(col * a.i) >> 12`), distinct from the
//!   sprite-path `entity_project`.
//!
//! The eight-way image sharing (`c.e:(II)Z` cross-model dedup via `f197a` and the
//! final "same file id" slot-copy loop in `m97c`) is a memory-sharing collapse
//! (R4): each model here owns its decoded images, an observable-identical result.
//! The per-frame bounding boxes `m97c` derives into `f191a` feed the entity bbox
//! `m96a`, not the paint, and are a recorded boundary (see [`crate::model`] docs
//! and `PORT_PROGRESS.md`).

use gothic_jvm::ishr;

use gothic_me::graphics::{Graphics, TOP_LEFT};

use crate::game::{EntityRef, Game, Model};
use crate::world::{entity_row, entity_row_mut};

/// `c.f185d: [S` — the model-slot table: for slot `i`, `[i*2] = the /0NN.mdl file
/// id`, `[i*2+1] = a flag`. Verbatim from the recovered `c.<clinit>` literal.
/// Slot 0 → `100.mdl`, 1 → `101.mdl`, … 7 → `107.mdl`.
pub const F185D: [i16; 16] = [
    100, 1, 101, 0, 102, 0, 103, 0, 104, 0, 105, 0, 106, 0, 107, 0,
];

/// The high 16 bits of an `int` (`0xFFFF0000`) — the packed-field mask.
const MASK_HI: i32 = 0xFFFF0000u32 as i32;

// ===========================================================================
// The entity model-state accessors (col 6/7/8 packed fields + the col 9/10
// channel bytes). Each mirrors a `c.*(int[])` accessor; all gate on `col3 & 4`.
// ===========================================================================

/// `c.p:([I)I` — the part index `iP` (`col6` low; valid 0..=17). `-1` off-model.
fn model_ip(row: &[i32]) -> i32 {
    if (row[3] & 4) != 0 {
        let s2 = (row[6] & 0xFFFF) as i16 as i32;
        if (0..=17).contains(&s2) {
            return s2;
        }
    }
    -1
}

/// `c.u:([I)I` — the stream-entry index `iU` (`col7` low). `-1` off-model.
fn model_iu(row: &[i32]) -> i32 {
    if (row[3] & 4) == 0 {
        return -1;
    }
    (row[7] & 0xFFFF) as i16 as i32
}

/// `c.q:([I)I` — the model slot `iQ` (`col7` high; valid 0..models.len()). `-1`
/// off-model or out of range.
fn model_iq(g: &Game, row: &[i32]) -> i32 {
    if (row[3] & 4) != 0 {
        let s2 = ((row[7] & MASK_HI) >> 16) as i16 as i32;
        if s2 >= 0 && s2 < g.canvas.models.len() as i32 {
            return s2;
        }
    }
    -1
}

/// `c.e:([I)I` — the frame index `iE` (`col8` low). `-1` off-model.
fn model_ie(row: &[i32]) -> i32 {
    if (row[3] & 4) == 0 {
        return -1;
    }
    (row[8] & 0xFFFF) as i16 as i32
}

/// `c.s:([I)I` — the state index `iS` (`col8` high). `-1` off-model.
fn model_is(row: &[i32]) -> i32 {
    if (row[3] & 4) == 0 {
        return -1;
    }
    ((row[8] & MASK_HI) >> 16) as i16 as i32
}

/// `c.b:([II)V` — set the part index `iP` (`col6` low) to `i2`.
fn set_ip(row: &mut [i32], i2: i32) {
    row[6] &= MASK_HI;
    row[6] |= (i2 as i16 as i32) & 0xFFFF;
}

/// `c.a:([II)V` — set the animation time counter `g` (`col6` high) to `i2`.
fn set_g1(row: &mut [i32], i2: i32) {
    row[6] &= 0xFFFF;
    row[6] |= ((i2 as i16 as i32) << 16) & MASK_HI;
}

/// `c.c:([II)V` — set the stream-entry index `iU` (`col7` low) to `i2`.
fn set_iu(row: &mut [i32], i2: i32) {
    row[7] &= MASK_HI;
    row[7] |= (i2 as i16 as i32) & 0xFFFF;
}

/// `c.m89d:([II)I` — read channel byte `i2` (0..8), packed 4-per-int across
/// `col9`/`col10`. Out of range reads back 0.
fn channel_get(row: &[i32], i2: i32) -> i32 {
    if !(0..8).contains(&i2) {
        return 0;
    }
    (row[(9 + (i2 >> 2)) as usize] >> ((i2 & 3) << 3)) & 255
}

/// The model at slot `iq`, or `None` (Java `f188b[iQ] == null`).
fn model_of(g: &Game, iq: i32) -> Option<&Model> {
    g.canvas.models.get(iq as usize).and_then(|m| m.as_ref())
}

/// `c.h:([I)I` — channel-group A count = `f194a[iQ].length` (int-matrix count).
fn model_h(g: &Game, row: &[i32]) -> i32 {
    let iq = model_iq(g, row);
    if iq == -1 {
        return -1;
    }
    match model_of(g, iq) {
        Some(m) => m.matrices.len() as i32,
        None => -1,
    }
}

/// `c.m90e:([II)I` — group-A bound: `f194a[iQ][i2].length` (matrix rows).
fn model_m90e(g: &Game, row: &[i32], i2: i32) -> i32 {
    let iq = model_iq(g, row);
    if iq != -1 {
        if let Some(m) = model_of(g, iq) {
            if i2 >= 0 && (i2 as usize) < m.matrices.len() {
                return m.matrices[i2 as usize].len() as i32;
            }
        }
    }
    -1
}

/// `c.j:([I)I` — channel-group B count = `f195c[iQ].length` (trailing bytes).
fn model_j(g: &Game, row: &[i32]) -> i32 {
    let iq = model_iq(g, row);
    if iq == -1 {
        return -1;
    }
    match model_of(g, iq) {
        Some(m) => m.tail.len() as i32,
        None => -1,
    }
}

/// `c.f:([II)I` — group-B bound: `f195c[iQ][i2]` (a trailing byte, signed).
fn model_f(g: &Game, row: &[i32], i2: i32) -> i32 {
    let iq = model_iq(g, row);
    if iq != -1 {
        if let Some(m) = model_of(g, iq) {
            if i2 >= 0 && (i2 as usize) < m.tail.len() {
                return m.tail[i2 as usize] as i32;
            }
        }
    }
    -1
}

/// `c.m93a:([I)I` — channel-group C count = `f193b[iQ].length` (blob count).
fn model_m93a(g: &Game, row: &[i32]) -> i32 {
    let iq = model_iq(g, row);
    if iq == -1 {
        return -1;
    }
    match model_of(g, iq) {
        Some(m) => m.blobs.len() as i32,
        None => -1,
    }
}

/// `c.m94a:([II)I` — group-C bound: `f193b[iQ][i2].length` (blob length).
fn model_m94a(g: &Game, row: &[i32], i2: i32) -> i32 {
    let iq = model_iq(g, row);
    if iq != -1 {
        if let Some(m) = model_of(g, iq) {
            if i2 >= 0 && (i2 as usize) < m.blobs.len() {
                return m.blobs[i2 as usize].len() as i32;
            }
        }
    }
    -1
}

/// `c.m91c:([II)I` — group-A channel value at index `i2`, bounded by `m90e`;
/// `-1` if off-model or out of the matrix. The `(i2 >= 0 || i2 < iH)` disjunction
/// is faithful to the bytecode (always-true for `i2 >= 0`).
fn chan_a(g: &Game, row: &[i32], i2: i32) -> i32 {
    if model_iq(g, row) == -1 {
        return -1;
    }
    let ih = model_h(g, row);
    if i2 >= 0 || i2 < ih {
        let v = channel_get(row, i2);
        if v >= 0 && v < model_m90e(g, row, i2) {
            return v;
        }
    }
    -1
}

/// `c.m92b:([II)I` — group-B channel value at index `i2` (offset by `h`), bounded
/// by `f`; `-1` if off-model or out of range.
fn chan_b(g: &Game, row: &[i32], i2: i32) -> i32 {
    if model_iq(g, row) == -1 {
        return -1;
    }
    let ij = model_j(g, row);
    if i2 >= 0 || i2 < ij {
        let v = channel_get(row, model_h(g, row).wrapping_add(i2));
        if v >= 0 && v < model_f(g, row, i2) {
            return v;
        }
    }
    -1
}

/// `c.g:([II)I` — group-C channel value at index `i2` (offset by `h + j`), bounded
/// by `m94a`; `-1` if off-model or out of range.
fn chan_c(g: &Game, row: &[i32], i2: i32) -> i32 {
    if model_iq(g, row) == -1 {
        return -1;
    }
    let m93a = model_m93a(g, row);
    if i2 >= 0 || i2 < m93a {
        let off = model_h(g, row)
            .wrapping_add(model_j(g, row))
            .wrapping_add(i2);
        let v = channel_get(row, off);
        if v >= 0 && v < model_m94a(g, row, i2) {
            return v;
        }
    }
    -1
}

/// `c.f:([II)V` (`m95f`) — `set_anim`. Switch a model character to part `i2`
/// (the walk/idle/attack animation selector): reset the animation time (`col6`
/// high) and stream-entry index (`col7` low), then set the part index (`col6`
/// low). A no-op off-model (`col3 & 4 == 0`) or when already on part `i2`.
/// Consumed by [`render_model`] via `model_ip`. Numeric shape `[iand, ior, iand,
/// ior, iand, ior]` (the three packed-field writes).
pub fn set_anim(row: &mut [i32], i2: i32) {
    if (row[3] & 4) == 0 || model_ip(row) == i2 {
        return;
    }
    set_g1(row, 0);
    set_iu(row, 0);
    set_ip(row, i2);
}

/// [`set_anim`] on an entity handle (resolves the mutable row, then writes it).
pub fn set_anim_entity(g: &mut Game, er: EntityRef, i2: i32) {
    set_anim(entity_row_mut(g, er), i2);
}

// ===========================================================================
// render_model
// ===========================================================================

/// `c.d:([I,Ljavax/microedition/lcdui/Graphics;)V` — `render_model`. Draw one
/// composed-character figure (the player `0x10` / a creature `0x20`) at its
/// projected world point. Up to four layered parts (`i3` 0..4): the attach row
/// (`col8` state) names each part's sprite `b3`, the frame-meta table routes it
/// through the per-part animation channels (`chan_a`/`chan_b`/`chan_c`) — picking
/// the animation-frame multiplier `i4`, the part substitution `b3`, and the image
/// variant `i6` — and the region table gives the sub-rectangle `[offX, offY, w, h]`
/// and anchor `(b5, b6)` for the blit of `images[b3][i6]`.
///
/// The whole Java body is wrapped in `try { … } catch (Exception) {}`: any array
/// index that would throw silently ends the method (parts already drawn stay). We
/// mirror that by returning early wherever an index would be out of bounds, so a
/// malformed/partial model degrades to fewer parts, never a panic (R10).
///
/// Only the identity part orientation (`b4 >= 0`) paints; the mirrored orientation
/// (`b4 < 0`, Nokia manipulation `8192`/`FLIP_HORIZONTAL`) is reference-gated
/// (R10/D23/D38) — skipped, not guessed. Numeric shape `[imul, iadd, imul, ishr,
/// isub, imul, imul, iadd, …]` (the `iU*5` stream index, the `b3*6` meta stride,
/// the `b4*7 + i4*s3*7` region stride, the `(col*a.i)>>12` projection).
pub fn render_model(g: &Game, gfx: &mut Graphics, er: EntityRef) {
    let row = entity_row(g, er);
    let a_i = g.world.tile_w; // a.i
    let cam_x = g.canvas.camera_x; // f166q
    let cam_y = g.canvas.camera_y; // f167c

    let iu = model_iu(row);
    let ip = model_ip(row);
    let iq = model_iq(g, row);
    let mut ie = model_ie(row);
    let mut is = model_is(row);

    // Gate: MODEL flag + a loaded, in-range model slot.
    if (row[3] & 4) == 0 || iq == -1 {
        return;
    }
    let model = match model_of(g, iq) {
        Some(m) => m,
        None => return,
    };

    // Clamp iE (frame) into the stream/attach tables, iS (state) into the attach.
    if ie >= model.streams.len() as i32 || ie < 0 {
        ie = 0;
    }
    let ie_u = ie as usize;
    if ie_u >= model.streams.len() || ie_u >= model.attach.len() {
        return; // an empty model (no frames) — nothing to draw.
    }
    let attach_frame = &model.attach[ie_u];
    if is >= attach_frame.len() as i32 || is < 0 {
        is = 0;
    }
    if attach_frame.is_empty() {
        return;
    }
    let attach_row = &attach_frame[is as usize]; // 68 bytes

    // Gate: a valid part, and the stream-entry index in range for this part.
    let stream_frame = &model.streams[ie_u];
    // Java: `iP < 0 || iP >= 17` (the 17-part bound) plus the stream-frame guard.
    if !(0..17).contains(&ip) || ip as usize >= stream_frame.len() {
        return;
    }
    let part_stream = &stream_frame[ip as usize];
    let len = part_stream.len() as i32;
    if iu.wrapping_mul(5) < -len || iu.wrapping_mul(5) >= len {
        return;
    }
    let i2 = 1i32.wrapping_add(iu.wrapping_mul(5));

    for i3 in 0..4i32 {
        // b2 = attach[(iP*4)+i3] — the sprite id for part slot i3 (-1 = empty).
        let attach_idx = (ip.wrapping_mul(4)).wrapping_add(i3);
        let b2 = match attach_row.get(attach_idx as usize) {
            Some(&b) => b as i32,
            None => return,
        };
        let mut b3 = b2;
        if b2 == -1 {
            continue;
        }

        // s2/s3/s4 from the ORIGINAL part's 6-short frame-meta record.
        let meta = &model.meta;
        let meta_i4 = meta_at(meta, b3, 2);
        let s3;
        let s4;
        match (meta_i4, meta_at(meta, b3, 3), meta_at(meta, b3, 5)) {
            (Some(s2), Some(v3), Some(v5)) => {
                // i4 = the animation-frame multiplier (group-B channel s2).
                let i4 = if s2 != -1 {
                    let v = chan_b(g, row, s2 as i32);
                    if v == -1 {
                        0
                    } else {
                        v
                    }
                } else {
                    0
                };
                s3 = v3 as i32;
                s4 = v5 as i32;

                // Part substitution: b3 = blobs[s4][i5] (group-C channel s4).
                if s4 != -1 {
                    let i5 = {
                        let v = chan_c(g, row, s4);
                        if v == -1 {
                            0
                        } else {
                            v
                        }
                    };
                    b3 = match model
                        .blobs
                        .get(s4 as usize)
                        .and_then(|blob| blob.get(i5 as usize))
                    {
                        Some(&b) => b as i32,
                        None => return,
                    };
                }

                // s5 = meta[b3*6+1] — the image-variant channel (group A). The
                // loader force-clears it to -1, so in practice i6 stays 0; ported
                // faithfully so a model that carried a live variant channel would
                // pick images[b3][i6].
                let s5 = match meta_at(meta, b3, 1) {
                    Some(v) => v as i32,
                    None => return,
                };
                let i6 = if s5 != -1 {
                    let v = chan_a(g, row, s5);
                    if v == -1 {
                        0
                    } else {
                        v
                    }
                } else {
                    0
                };

                // b4 = the region-record selector for this slot from the stream.
                let b4 = match part_stream.get((i2.wrapping_add(i3)) as usize) {
                    Some(&b) => b as i32,
                    None => return,
                };

                // The decoded image (variant i6 == 0). A missing image ends the
                // method (Java would NPE past the `b(iArr,s5,i6)` no-op reload).
                let img = match model
                    .images
                    .get(b3 as usize)
                    .and_then(|variants| variants.get(i6 as usize))
                    .and_then(|slot| slot.as_ref())
                {
                    Some(im) => im,
                    None => return,
                };

                // Project the entity point (cols 4/5) to screen, camera-offset.
                let i9 = ishr(row[4].wrapping_mul(a_i), 12).wrapping_sub(cam_x);
                let i10 = ishr(row[5].wrapping_mul(a_i), 12).wrapping_sub(cam_y);

                let region = match model.regions.get(b3 as usize) {
                    Some(r) => r,
                    None => return,
                };
                let rlen = region.len() as i32;

                if b4 >= 0 {
                    // The identity orientation.
                    let i11 =
                        (b4.wrapping_mul(7)).wrapping_add(i4.wrapping_mul(s3).wrapping_mul(7));
                    let mut i12 = i11;
                    if i11 < 0 || i12 >= rlen {
                        i12 = 0;
                    }
                    // A record needs 7 bytes from i12; a short tail ends the method.
                    if i12 < 0 || i12.wrapping_add(6) >= rlen {
                        return;
                    }
                    let i12u = i12 as usize;
                    let b5 = region[i12u + 1] as i32; // anchor x
                    let b6 = region[i12u + 2] as i32; // anchor y
                    let clip_w = region[i12u + 3] as i32;
                    let clip_h = region[i12u + 4] as i32;
                    let off_x = region[i12u + 5] as i32;
                    let off_y = region[i12u + 6] as i32;

                    let (cx, cy, cw, ch) = (
                        gfx.clip_x(),
                        gfx.clip_y(),
                        gfx.clip_width(),
                        gfx.clip_height(),
                    );
                    gfx.clip_rect(
                        i9.wrapping_add(off_x),
                        i10.wrapping_add(off_y),
                        clip_w,
                        clip_h,
                    );
                    gfx.draw_image(
                        img,
                        i9.wrapping_add(off_x).wrapping_sub(b5),
                        i10.wrapping_add(off_y).wrapping_sub(b6),
                        TOP_LEFT,
                    );
                    gfx.set_clip(cx, cy, cw, ch);
                } else {
                    // The mirrored orientation (Nokia manipulation 8192,
                    // FLIP_HORIZONTAL). The same reference-gated flip family as the
                    // tile/sprite blits (R10/D23/D38) — the source row order / anchor
                    // is pinned against the reference before implementation, never
                    // guessed. Omitted, not painted; the part leaves its cell blank.
                }
            }
            // A meta index out of range would throw in Java → end the method.
            _ => return,
        }
    }
}

/// Read `meta[b3*6 + k]` with the Java-exception→bail contract: `None` if the
/// index (including a negative `b3`) is out of range.
#[inline]
fn meta_at(meta: &[i16], b3: i32, k: i32) -> Option<i16> {
    let idx = b3.wrapping_mul(6).wrapping_add(k);
    if idx < 0 {
        return None;
    }
    meta.get(idx as usize).copied()
}

#[cfg(test)]
mod tests {
    //! Hermetic proofs (R3) for the composed-character model render: a synthetic
    //! one-part model paints its part frame over the background; the model flag
    //! (`col3 & 4`) gates the whole render; the mirrored part orientation
    //! (`b4 < 0`) is reference-gated (the D23/D38 flip boundary — no guessed
    //! pixels); and `set_anim` selects the part while resetting the anim counters.
    //! Synthetic data only — no `_originals`.

    use super::*;
    use crate::class_init_all;
    use crate::game::EntitySource;
    use gothic_me::Image;

    const GREEN: u32 = 0xFF00_FF00;
    const WHITE: u32 = 0xFFFF_FFFF; // Image::create_mutable's unpainted fill.

    fn count(img: &Image, c: u32) -> usize {
        img.pixels().iter().filter(|&&p| p == c).count()
    }

    /// A minimal one-frame, one-state, one-part model whose part 0 slot 0 draws
    /// sprite `0` as an 8×8 sub-rectangle of a solid-green 16×16 image.
    fn one_part_model(b4_slot0: i8) -> Model {
        // Section 1 streams: 1 frame × 17 parts; part 0 has one 5-byte entry
        // `[duration, slot0=b4, -1, -1, -1]`, the rest empty.
        let mut parts: Vec<Vec<i8>> = vec![Vec::new(); 17];
        parts[0] = vec![0, b4_slot0, -1, -1, -1];
        let streams = vec![parts];

        // Section 2 attach: 1 frame × 1 state × 68 bytes; part 0 slot 0 → sprite 0.
        let mut attach_row = vec![-1i8; 68];
        attach_row[0] = 0; // (part 0, slot 0) → sprite id 0
        let attach = vec![vec![attach_row]];

        // Section 3 meta: sprite 0's 6 shorts `[_, s5=-1, s2=-1, s3=1, _, s4=-1]`
        // (no live channels; the loader forces slot 1 to -1).
        let meta = vec![0, -1, -1, 1, 0, -1];

        // Section 7 region: sprite 0's 7-byte record `[_, ax=0, ay=0, w=8, h=8,
        // offx=0, offy=0]`.
        let regions = vec![vec![0i8, 0, 0, 8, 8, 0, 0]];

        // Section 7 image: sprite 0 variant 0 = a solid-green 16×16 page.
        let img = Image::from_argb(16, 16, vec![GREEN; 16 * 16]);
        let images = vec![vec![Some(img)]];

        Model {
            streams,
            attach,
            meta,
            blobs: Vec::new(),
            matrices: Vec::new(),
            tail: Vec::new(),
            regions,
            images,
        }
    }

    /// A player-shaped model entity (`col3 = 0x10 | 4`) at fixed-point tile (5, 5),
    /// model slot 0, part 0, frame 0, all channels 0.
    fn model_world(col3: i32, model: Model) -> (Game, EntityRef) {
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.screen_width = 240;
        g.canvas.screen_height = 320;
        g.world.tile_w = 16; // a.i
        g.canvas.camera_x = 0;
        g.canvas.camera_y = 0;
        g.canvas.models[0] = Some(model);

        let mut row = vec![0i32; 12];
        row[3] = col3;
        row[4] = 5 << 12; // fixed-point x → screen (5<<12)*16>>12 = 80
        row[5] = 5 << 12; // fixed-point y → 80
        row[6] = 0; // iP=0, g=0
        row[7] = 0; // iU=0, iQ=0 (model slot 0)
        row[8] = 0; // iE=0, iS=0
        g.canvas.placement_objects = vec![row];
        let er = EntityRef {
            src: EntitySource::Object,
            row: 0,
        };
        (g, er)
    }

    #[test]
    fn render_model_paints_one_part() {
        let (g, er) = model_world(0x10 | 4, one_part_model(0));
        let mut fb = Image::create_mutable(240, 320);
        {
            let mut gfx = Graphics::new(&mut fb);
            render_model(&g, &mut gfx, er);
        }
        let painted = count(&fb, GREEN);
        assert!(painted > 0, "the composed model part painted no pixels");
        assert!(
            painted <= 8 * 8,
            "the part painted {painted} px — more than its 8×8 region"
        );
    }

    #[test]
    fn render_model_gated_by_model_flag() {
        // col3 without bit 4: q(iArr) == -1 → the whole render is a no-op.
        let (g, er) = model_world(0x10, one_part_model(0));
        let mut fb = Image::create_mutable(240, 320);
        {
            let mut gfx = Graphics::new(&mut fb);
            render_model(&g, &mut gfx, er);
        }
        assert_eq!(
            count(&fb, GREEN),
            0,
            "a model-flag-clear entity must paint nothing"
        );
        assert_eq!(
            count(&fb, WHITE),
            240 * 320,
            "the gated frame must stay the unpainted background"
        );
    }

    #[test]
    fn render_model_gates_the_mirrored_part() {
        // b4 < 0 selects the Nokia FLIP_HORIZONTAL (8192) orientation — reference-
        // gated (R10/D23/D38). The part must not paint (no guessed flipped pixels).
        let (g, er) = model_world(0x10 | 4, one_part_model(-1));
        let mut fb = Image::create_mutable(240, 320);
        {
            let mut gfx = Graphics::new(&mut fb);
            render_model(&g, &mut gfx, er);
        }
        assert_eq!(
            count(&fb, GREEN),
            0,
            "the mirrored part orientation must be reference-gated (no flip pixels)"
        );
    }

    #[test]
    fn set_anim_selects_the_part_and_resets_counters() {
        // A model entity currently on part 3 with a non-zero anim time / stream
        // index; set_anim(5) switches the part and clears the counters.
        let mut row = vec![0i32; 12];
        row[3] = 0x20 | 4; // a creature model
        row[6] = 3 | (7 << 16); // iP=3, g=7
        row[7] = 9 | (2 << 16); // iU=9, iQ=2
        set_anim(&mut row, 5);
        assert_eq!(row[6] & 0xFFFF, 5, "set_anim did not select part 5");
        assert_eq!(
            (row[6] & MASK_HI) >> 16,
            0,
            "set_anim did not reset the time"
        );
        assert_eq!(
            row[7] & 0xFFFF,
            0,
            "set_anim did not reset the stream index"
        );
        assert_eq!(
            (row[7] & MASK_HI) >> 16,
            2,
            "set_anim must not disturb the model slot"
        );

        // Already on part 5, or off-model: no-op.
        let mut same = row.clone();
        set_anim(&mut same, 5);
        assert_eq!(same, row, "set_anim on the same part must be a no-op");
        let mut off = vec![0i32; 12];
        off[3] = 0x20; // model flag clear
        off[6] = 3;
        set_anim(&mut off, 5);
        assert_eq!(
            off[6] & 0xFFFF,
            3,
            "set_anim off-model must not change the part"
        );
    }
}
