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
//!   the region table gives the sub-rectangle + anchor for the blit. BOTH the
//!   **identity** part orientation (`b4 >= 0`) AND the mirrored orientation
//!   (`b4 < 0`, Nokia `DirectGraphics` manipulation `8192` = `FLIP_HORIZONTAL`)
//!   paint — the mirror via the shared `draw_image_flipped`, the same primitive as
//!   the tile/sprite case-2 flip (retires the D23/D38 model-part boundary).
//! - **The walk animation (`c.f:([II)V`, `m95f`, [`set_anim`]):** ported. It writes
//!   the model part index (`col6` low) gated on the MODEL flag (`col3 & 4`),
//!   consumed by `render_model`, so a moving character animates. This is the
//!   MODEL animation state, separate from the SPRITE-path `col10` stepper
//!   (`anim_advance`/`c.g`) wired in increment 20.
//! - **The per-entity model position (`col4`/`col5`):** the fixed-point world
//!   point `render_model` projects (`(col * a.i) >> 12`), distinct from the
//!   sprite-path `entity_project`.
//!
//! The eight-way image-sharing scan (`c.e:(II)Z`) and the final same-file-id slot
//! propagation in `m97c` are both ported. Rust clones immutable Image/Model handles
//! where Java aliases array references (R4). The complete per-frame bounding-box
//! table `f191a`, consumed by `m96a`, is also derived during [`load_model`].

use gothic_jvm::ishr;

use gothic_me::create_image_region;
use gothic_me::graphics::{Graphics, TOP_LEFT};

use crate::game::{EntityRef, Game, Model};
use crate::jio::ByteSource;
use crate::shell_resource::get_resource_stream;
use crate::sprite::{close_sprite_index, ensure_sprite_index_open, load_png_asset};
use crate::world::{entity_row, entity_row_mut};

/// `c.s:()V` — `alloc_model_slots`: (re)allocate the eight composed-character
/// model slots. Retail sizes the NINE per-slot arrays (`f188b`/`f189a`/`f190c`/
/// `f192a`/`f193b`/`f194a`/`f195c`/`f196a`/the `[[[[S`) to 8; the Rust `models`
/// owner collapses those into one `Option<Model>` per slot (R4), so the alloc
/// is one fresh `vec![None; 8]`. Called by the boot engine build (case 1).
pub fn alloc_model_slots(g: &mut crate::game::Game) {
    g.canvas.models = (0..8).map(|_| None).collect(); // new ...[8] x9 -> one owner
}

/// `c.f185d: [S` — the model-slot table: for slot `i`, `[i*2] = the /0NN.mdl file
/// id`, `[i*2+1] = a flag`. Verbatim from the recovered `c.<clinit>` literal.
/// Slot 0 → `100.mdl`, 1 → `101.mdl`, … 7 → `107.mdl`.
pub const F185D: [i16; 16] = [
    100, 1, 101, 0, 102, 0, 103, 0, 104, 0, 105, 0, 106, 0, 107, 0,
];

/// `c.f187a: [[B` — the per-model-slot animation-state map (8 slots × 7 columns; each
/// column a direction/state → frame index). Verbatim from the recovered `c.<clinit>`
/// literal. Read by spawn-init's `set_ie(row, f187a[0][0])` (= 0) and by the ported
/// [`weapon_anim_select`] (`m76b`, `f187a[iQ][0..4]`). The selector is wired both in
/// spawn initialization and in the two armed attack commits.
pub const F187A: [[i8; 7]; 8] = [
    [0, 1, 1, 3, 3, 2, 0],
    [0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 1, 1, 0, 0],
    [0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 1, 1, 0, 0],
    [0, 0, 0, 1, 1, 0, 0],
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

/// `c.g:([I)I` — the animation-time counter `g` (`col6` high), signed. `-1` off-model.
/// The per-tick advance ([`advance_model_anim`]) reads and re-stamps this via [`set_g1`].
fn model_g(row: &[i32]) -> i32 {
    if (row[3] & 4) == 0 {
        return -1;
    }
    ((row[6] & MASK_HI) >> 16) as i16 as i32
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

/// `c.c:([I)I` — number of frames in the entity's selected model slot, or -1
/// off-model / outside the slot arena.
pub(crate) fn model_frame_count(g: &Game, row: &[i32]) -> i32 {
    if (row[3] & 4) == 0 {
        return -1;
    }
    let iq = model_iq(g, row);
    if iq == -1 {
        return -1;
    }
    g.canvas.models[iq as usize]
        .as_ref()
        .expect("model slot populated")
        .streams
        .len() as i32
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

/// `c.a: [B` (jadx `f186a`) — the Mascot part-remap the anchor read applies with
/// `z2`: parts 0-3 remap to 4-7, 4-7 stay (-1), 8-16 remap into 4-7/4. Verbatim
/// from the recovered `c.<clinit>` literal.
pub(crate) const F186A: [i8; 17] = [4, 5, 6, 7, -1, -1, -1, -1, 4, 5, 6, 7, 4, 5, 6, 7, 4];

/// `c.a:([IZ)[S` (jadx `m96a`) — `mascot_frame_anchor`: the entity's current
/// Mascot frame box `[minX, minY, maxX, maxY]` out of the model's derived
/// `anchors` table. A non-model row (`col3 & 4 == 0`) zeroes the retail out
/// scratch (`f198a` — a D6 local here) and yields `None`; an unloaded model
/// slot yields `None`. With `z2` the part remaps through [`F186A`] (a `-1`
/// keeps the part) and the run index pins to 0. The frame/state indices clamp
/// to 0 when out of range, exactly as retail. The scratch return collapses to
/// the owned `[i16; 4]` (D6).
pub(crate) fn mascot_frame_anchor(g: &Game, row: &[i32], z2: bool) -> Option<[i16; 4]> {
    if (row[3] & 4) == 0 {
        return None; // f198a zeroed + null — the scratch is a D6 local
    }
    let iq = model_iq(g, row);
    if iq == -1 {
        return None;
    }
    // f196a[iQ] == null -> null (the collapsed owner).
    let model = g.canvas.models[iq as usize].as_ref()?;
    let mut ie = model_ie(row);
    let is_ = model_is(row);
    let mut ip = model_ip(row);
    let mut iu = model_iu(row);
    if z2 {
        if F186A[ip as usize] != -1 {
            ip = F186A[ip as usize] as i32;
        }
        iu = 0;
    }
    if ie < 0 || ie as usize >= model.anchors.len() {
        ie = 0;
    }
    let mut is2 = is_;
    if is2 < 0 || is2 as usize >= model.anchors[ie as usize].len() {
        is2 = 0;
    }
    let mut out = [0i16; 4];
    for (i2, slot) in out.iter_mut().enumerate() {
        *slot = model.anchors[ie as usize][is2 as usize][ip as usize][(iu as usize) * 4 + i2];
    }
    Some(out)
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

/// `c.c:([III)V` — write channel byte `i2` (0..8, packed 4-per-int across `col9`/`col10`)
/// to `i3 & 255`. Out of range is a no-op. The primitive the group-A/B/C setters call.
/// R8: `255 << (i5<<3)` is an `int` shift (the top-byte mask goes negative faithfully).
fn channel_set(row: &mut [i32], i2: i32, i3: i32) {
    if !(0..8).contains(&i2) {
        return;
    }
    let i4 = (i2 >> 2) as usize;
    let i5 = i2 & 3;
    let idx = 9 + i4;
    row[idx] &= 255i32.wrapping_shl((i5 << 3) as u32) ^ -1; // & ((255 << (i5<<3)) ^ -1)
    row[idx] |= (i3 & 255).wrapping_shl((i5 << 3) as u32);
}

/// `c.e:([II)V` — set the model FRAME index `iE` (`col8` low) to `i2` and RESET the
/// dependent counters (state `iS = 0`, anim-time `g = 0`, stream index `iU = 0`). A no-op
/// off-model (`col3 & 4 == 0`). The spawn-init calls it with `f187a[0][0]` (= 0).
pub(crate) fn set_ie(row: &mut [i32], i2: i32) {
    if (row[3] & 4) == 0 {
        return;
    }
    row[8] &= MASK_HI;
    row[8] |= (i2 as i16 as i32) & 0xFFFF;
    set_is(row, 0); // i(iArr, 0)
    set_g1(row, 0); // a(iArr, 0)
    set_iu(row, 0); // c(iArr, 0)
}

/// `c.i:([II)V` — set the model STATE index `iS` (`col8` high) to `i2`. A no-op off-model.
fn set_is(row: &mut [i32], i2: i32) {
    if (row[3] & 4) == 0 {
        return;
    }
    row[8] &= 0xFFFF;
    row[8] |= ((i2 as i16 as i32) << 16) & MASK_HI;
}

/// `c.d:([I)I` — number of animation states for the entity's selected frame,
/// or -1 when its model slot/frame is invalid.
pub(crate) fn model_state_count(g: &Game, row: &[i32]) -> i32 {
    let iq = model_iq(g, row);
    if iq == -1 {
        return -1;
    }
    let ie = model_ie(row);
    let model = g.canvas.models[iq as usize]
        .as_ref()
        .expect("model slot populated");
    if ie < 0 || ie as usize >= model.attach.len() {
        return -1;
    }
    model.attach[ie as usize].len() as i32
}

/// `c.b:(I[I)V` — select a creature's model frame/state for its weapon class.
/// A null weapon definition is a no-op; class 1 additionally validates its
/// requested state against the mapped frame before the common frame/state clamps.
pub(crate) fn weapon_anim_select(g: &mut Game, index: usize, weapon_def: Option<&[i32]>) {
    let Some(weapon_def) = weapon_def else {
        return;
    };
    let iq = model_iq(g, &g.canvas.npc_entities[index]);
    let mut frame = F187A[iq as usize][0] as i32;
    match weapon_def[15] {
        0 => frame = F187A[iq as usize][1] as i32,
        1 => {
            let mut state_count = 0i32;
            let mapped = F187A[iq as usize][2] as i32;
            let model = g.canvas.models[iq as usize]
                .as_ref()
                .expect("model slot populated");
            if mapped < model.attach.len() as i32 {
                state_count = model.attach[mapped as usize].len() as i32;
            }
            if weapon_def[16] > state_count {
                frame = F187A[iq as usize][1] as i32;
            } else {
                frame = F187A[iq as usize][2] as i32;
            }
        }
        2 => frame = F187A[iq as usize][3] as i32,
        3 => frame = F187A[iq as usize][4] as i32,
        _ => {}
    }
    let mut state = weapon_def[16];
    let row_snapshot = g.canvas.npc_entities[index].clone();
    if frame >= model_frame_count(g, &row_snapshot) {
        frame = 0;
    }
    set_ie(&mut g.canvas.npc_entities[index], frame);
    let row_snapshot = g.canvas.npc_entities[index].clone();
    if state >= model_state_count(g, &row_snapshot) {
        state = 0;
    }
    set_is(&mut g.canvas.npc_entities[index], state);
}

/// `c.X:()V` — select the player's composed-model frame/state from the equipped
/// weapon class, with the active spell slot forcing the casting page. This is
/// the player counterpart of [`weapon_anim_select`], but retail uses the fixed
/// slot-0 animation map and the player inventory/state owners.
#[allow(unused_assignments)] // retail seeds frame=0 before an exhaustive switch overwrites it
pub(crate) fn update_player_pose(g: &mut Game) {
    let weapon = crate::npc::equipped_weapon(g);
    let class = crate::npc::weapon_class(g, weapon.as_deref());
    let slot = g.canvas.player_state[42];
    let mut frame = 0i32;
    let mut state = 0i32;
    match class {
        0 => {
            frame = F187A[0][1] as i32;
            state = crate::world::entity_descriptor(g, &g.canvas.inventory[0][slot as usize])
                .unwrap()[16];
        }
        1 => {
            state = crate::world::entity_descriptor(g, &g.canvas.inventory[0][slot as usize])
                .unwrap()[16];
            let iq = model_iq(g, &g.canvas.player_state);
            let mut state_count = 0i32;
            let mapped = F187A[0][2] as i32;
            let model = g.canvas.models[iq as usize].as_ref().unwrap();
            if mapped < model.attach.len() as i32 {
                state_count = model.attach[mapped as usize].len() as i32;
            }
            if state > state_count {
                frame = F187A[0][1] as i32;
            } else {
                frame = mapped;
            }
        }
        2 => {
            frame = F187A[0][3] as i32;
            state = crate::world::entity_descriptor(g, &g.canvas.inventory[0][slot as usize])
                .unwrap()[16];
        }
        3 => {
            frame = F187A[0][4] as i32;
            state = crate::world::entity_descriptor(g, &g.canvas.inventory[0][slot as usize])
                .unwrap()[16];
        }
        4 => frame = F187A[0][5] as i32,
        _ => frame = F187A[0][0] as i32,
    }
    if g.canvas.player_state[45] != -1 {
        frame = F187A[0][5] as i32;
        state = 0;
    }
    let player = g.canvas.player_state.clone();
    if frame < 0 || frame >= model_frame_count(g, &player) {
        frame = 0;
    }
    if state < 0 || state >= model_state_count(g, &player) {
        state = 0;
    }
    if model_ie(&g.canvas.player_state) != frame {
        set_ie(&mut g.canvas.player_state, frame);
    }
    if model_is(&g.canvas.player_state) != state {
        set_is(&mut g.canvas.player_state, state);
    }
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

/// `c.a:([IZ)Z` — `advance_model_anim`. The per-tick WALK-CYCLE stepper: advance the
/// model animation TIME (`col6` high, `g`) by one and walk the current part's frame
/// stream (`streams[iE][iP]`, 5 bytes per entry, byte 0 = the entry's duration) until
/// the accumulated duration passes the new time, re-stamping the stream-entry index
/// `iU` (`col7` low) — the value [`render_model`] reads to pick this tick's pose frame.
/// Returns `true` when the animation reached/passed its end this tick (a moving character
/// then re-selects its pose via [`set_anim`]); with `z2` (loop) the counters wrap to the
/// start on that end. A no-op — returns `true` immediately — off-model (`col3 & 4 == 0`),
/// out of the 8 model slots, on an unloaded slot, or with `iP` outside `0..17`, matching
/// the Java guard.
///
/// Takes the model arena and the row by DISJOINT `g.canvas` field borrows (the row lives
/// in an entity table, the models beside it), so the reachable caller passes
/// `&g.canvas.models` and `&mut g.canvas.<table>[i]`. Numeric shape `[iadd, iadd, iadd]`
/// (the `iG+1` time bump, the `i5 += 5` stream stride, the `i6 += byte` duration
/// accumulate; the byte widens sign-extended, R8).
///
/// Java has no `try/catch` here, but a real model's animated part carries a non-empty
/// stream; an empty/short stream (which would `AIOOBE` in Java) is treated as "end
/// reached" (`true`) — the same degrade-not-panic leniency [`render_model`] applies (R10).
pub fn advance_model_anim(models: &[Option<Model>], row: &mut [i32], z2: bool) -> bool {
    let mut z3 = false;
    let ig = model_g(row); // g(iArr): col6 high (anim time)
    let ip = model_ip(row); // p(iArr): col6 low (part)
                            // iQ = q(iArr): col7 high, bounded by the model-arena length (Java `f188b.length`).
    let iq = if (row[3] & 4) != 0 {
        let s2 = ((row[7] & MASK_HI) >> 16) as i16 as i32;
        if s2 >= 0 && (s2 as usize) < models.len() {
            s2
        } else {
            -1
        }
    } else {
        -1
    };
    // Java: if (iQ < 0 || iQ >= 8 || f188b[iQ] == null || iP < 0 || iP >= 17) return true;
    if !(0..8).contains(&iq) || !(0..17).contains(&ip) {
        return true;
    }
    let model = match models.get(iq as usize).and_then(|m| m.as_ref()) {
        Some(m) => m,
        None => return true, // f188b[iQ] == null
    };

    let ie = model_ie(row); // e(iArr): col8 low (frame)
    let mut i2 = ie;
    if ie == -1 || i2 >= model.streams.len() as i32 {
        i2 = 0;
    }
    // The current part's frame stream. A missing frame/part or an empty stream would
    // AIOOBE in Java (no catch); degrade to "end reached" instead of panicking (R10).
    if i2 < 0 || (i2 as usize) >= model.streams.len() {
        return true;
    }
    let frame = &model.streams[i2 as usize];
    if (ip as usize) >= frame.len() {
        return true;
    }
    let part = &frame[ip as usize];
    if part.is_empty() {
        return true;
    }

    let mut i3 = ig.wrapping_add(1);
    let mut i4 = 0i32;
    let mut i5 = 0i32;
    let mut i6 = part[0] as i32; // f188b[iQ][i2][iP][0] — sign-extended byte
    while i6 < i3 {
        i5 = i5.wrapping_add(5);
        if i5 >= part.len() as i32 {
            if z2 {
                i3 = 1;
                i4 = 0;
            }
            z3 = true;
            break;
        }
        i6 = i6.wrapping_add(part[i5 as usize] as i32); // += f188b[iQ][i2][iP][i5]
        i4 += 1;
    }
    set_g1(row, i3); // a(iArr, i3): col6 high = new time
    set_iu(row, i4); // c(iArr, i4): col7 low = new stream-entry index iU
    z3
}

/// `c.b:([III)V` — write group-A channel `i2 = i3` (bounded by the matrix count `h`). A
/// no-op off-model. Phased borrow: read the model counts (shared), then write the row.
/// The `(i2 >= 0 || i2 < iH)` disjunction is faithful (always true for `i2 >= 0`).
fn chan_a_set(g: &mut Game, er: EntityRef, i2: i32, i3: i32) {
    let row = entity_row(g, er);
    if model_iq(g, row) == -1 {
        return;
    }
    let ih = model_h(g, row);
    if i2 >= 0 || i2 < ih {
        channel_set(entity_row_mut(g, er), i2, i3);
    }
}

/// `c.d:([III)V` — write group-B channel `i2 = i3` (offset by `h`, bounded by `j`/`f`).
fn chan_b_set(g: &mut Game, er: EntityRef, i2: i32, i3: i32) {
    let row = entity_row(g, er);
    if model_iq(g, row) == -1 {
        return;
    }
    let ij = model_j(g, row);
    if i2 < 0 || i2 >= ij {
        return;
    }
    let bound = model_f(g, row, i2);
    if i3 < 0 || i3 >= bound {
        return;
    }
    let off = model_h(g, row).wrapping_add(i2);
    channel_set(entity_row_mut(g, er), off, i3);
}

/// `c.a:([III)V` — write group-C channel `i2 = i3` (offset by `h + j`, bounded by
/// `m93a`/`m94a`).
fn chan_c_set(g: &mut Game, er: EntityRef, i2: i32, i3: i32) {
    let row = entity_row(g, er);
    if model_iq(g, row) == -1 {
        return;
    }
    let count = model_m93a(g, row);
    if i2 < 0 || i2 >= count {
        return;
    }
    let bound = model_m94a(g, row, i2);
    if i3 < 0 || i3 >= bound {
        return;
    }
    let off = model_h(g, row)
        .wrapping_add(model_j(g, row))
        .wrapping_add(i2);
    channel_set(entity_row_mut(g, er), off, i3);
}

/// `c.e` (`m75e`) spawn-init MODEL tail — the per-creature model binding + channel setup
/// (retires the D29 model-tail collapse for the VISIBLE part). Given a creature `er`
/// (its `col3` model flag already stamped by [`crate::world::build_entity_table`]) and its
/// def row `def` (`f112a[col11]`): bind the model slot (`(1 + def[1].lo) - 134`), seed the
/// frame/state (`iE = f187a[0][0] = 0`, `iS = 0`), and write the group-A/B/C variant
/// channels from `def[1].hi`/`def[4]`. The equipment roll (`a.b`), the armed-weapon range
/// override + `m76b`, and the final walk-pose `set_anim` are handled by the caller.
/// Faithful to c.java 11352–11380. Numeric shape `[iand, i2s, iand, ishr, i2s,
/// iand, i2b, ishr, iand, i2b, ishr, iand, i2b, iadd, isub, imul, isub]` (the def unpack +
/// the model-slot `(1+s3)-134` + the `i8 = (i8*-1)-1` negate).
pub fn init_model_entity(g: &mut Game, er: EntityRef, def: &[i32]) {
    let s3 = (def[1] & 0xFFFF) as i16 as i32; // (short)(def[1] & 0xFFFF)
    let s4 = ((def[1] & MASK_HI) >> 16) as i16 as i32; // (short)((def[1] & -65536) >> 16)
    let b2 = (def[4] & 0xFF) as i8 as i32; // (byte)(def[4] & 0xFF)
    let b3 = ((def[4] >> 8) & 0xFF) as i8 as i32; // (byte)((def[4] >> 8) & 0xFF)
    let mut i8 = ((def[4] >> 16) & 0xFF) as i8 as i32; // (byte)((def[4] >> 16) & 0xFF)

    set_model(g, er, (1 + s3) - 134); // d(q, (1 + s3) - 134)
    set_ie(entity_row_mut(g, er), F187A[0][0] as i32); // e(q, f187a[0][0])
    set_is(entity_row_mut(g, er), 0); // i(q, 0)

    let ih = model_h(g, entity_row(g, er)); // iH = h(q)
    if model_h(g, entity_row(g, er)) > 0 {
        chan_a_set(g, er, 0, s4); // b(q, 0, s4)
    }
    if def[4] != -1 {
        if ih >= 1 {
            chan_a_set(g, er, 1, b2); // b(q, 1, b2)
        }
        if i8 < 0 {
            i8 = i8.wrapping_neg().wrapping_sub(1); // (i8 * -1) - 1
            if model_m93a(g, entity_row(g, er)) > 0 {
                chan_c_set(g, er, 0, 1); // a(q, 0, 1)
            }
        } else if ih >= 2 {
            chan_a_set(g, er, 2, b3); // b(q, 2, b3)
        }
        if model_f(g, entity_row(g, er), 0) > 0 {
            chan_b_set(g, er, 0, i8); // d(q, 0, i8)
        }
    }
}

/// The model-state/channel reset in `c.f:(II)V` (`teleport_player`) after binding
/// the hero model: state zero, every A/B/C channel zero, then animation part zero.
pub(crate) fn reset_model_pose(g: &mut Game, er: EntityRef) {
    set_is(entity_row_mut(g, er), 0); // c.i(w, 0)
    let mut i = 0i32;
    while i < model_h(g, entity_row(g, er)) {
        chan_a_set(g, er, i, 0); // c.b(w, i, 0)
        i = i.wrapping_add(1);
    }
    i = 0;
    while i < model_j(g, entity_row(g, er)) {
        chan_b_set(g, er, i, 0); // c.d(w, i, 0)
        i = i.wrapping_add(1);
    }
    i = 0;
    while i < model_m93a(g, entity_row(g, er)) {
        chan_c_set(g, er, i, 0); // c.a(w, i, 0)
        i = i.wrapping_add(1);
    }
    set_anim(entity_row_mut(g, er), 0); // c.f(w, 0)
}

// ===========================================================================
// load_model (m97c) + set_model (d)
// ===========================================================================

/// `c.d:([II)V` — `set_model`. Bind entity `row` to model slot `i2` (lazy-loading
/// the `.mdl` on first use) and stamp `iQ` into `col7` high. A no-op off-model
/// (`col3 & 4 == 0`) or out of the 8-slot range. Mirrors Java's `d(iArr, i2)`.
pub fn set_model(g: &mut Game, row_read: EntityRef, i2: i32) {
    // The model-flag guard reads the row; the lazy load mutates `g.canvas.models`;
    // the slot stamp mutates the row. Split the borrows accordingly.
    if (entity_row(g, row_read)[3] & 4) == 0 || !(0..8).contains(&i2) {
        return;
    }
    if g.canvas.models.get(i2 as usize).map(|m| m.is_none()) != Some(false) {
        load_model(g, i2); // Java: if (f188b[i2] == null) m97c(i2);
    }
    let row = entity_row_mut(g, row_read);
    row[7] &= 0xFFFF;
    row[7] |= ((i2 as i16 as i32) << 16) & MASK_HI;
}

/// `c.c:(I)V` (`m97c`) — `load_model`. Decode the `.mdl` for model slot `i2`,
/// resolve each part image through cross-model reuse, embedded PNG bytes, or the
/// packed-first [`load_png_asset`] path, clamp its regions, derive its complete
/// Mascot anchor table, and publish the result to every slot naming the same mdl
/// file. Any caught read/decode/index failure leaves the requested slot `None`.
/// The nine Java per-slot arrays are one [`Model`] owner here (R4); sharing those
/// arrays therefore clones an immutable model value/Image handle.
pub fn load_model(g: &mut Game, i2: i32) {
    // Retail's first f188b[i2] access is outside its try/catch. Keep that invalid
    // slot failure surface instead of silently returning.
    let slot = i2 as usize;
    if g.canvas.models[slot].is_some() {
        return; // Java: if (f188b[i2] != null) return;
    }
    // s2 = f185d[i2*2] — the /0NN.mdl file id; build the padded resource path.
    let file_id = F185D[(i2 * 2) as usize] as i32;
    let mut prefix = if file_id < 10 {
        "/0".to_string()
    } else {
        "/".to_string()
    };
    if file_id < 100 {
        prefix.push('0');
    }
    let path = format!("{prefix}{file_id}.mdl");

    let loaded = (|| -> Option<Model> {
        let mut dis = get_resource_stream(g, &path)?;
        let mut model = parse_model(g, i2, &mut dis)?;

        // Retail closes the shared /i index immediately after the image/region
        // section, before the clamp and anchor derivation. Keep that lifetime even
        // when one of the following derived passes fails.
        close_sprite_index(g);
        clamp_model_regions(&mut model)?;
        model.anchors = derive_model_anchors(&model)?;
        Some(model)
    })();

    let model = match loaded {
        Some(model) => model,
        None => {
            g.canvas.models[slot] = None; // catch(Exception): f188b[i2] = null
            return;
        }
    };
    g.canvas.models[slot] = Some(model);

    // The original aliases all nine array owners into every other slot with the
    // same file id. Model/Image values are immutable after publication, so Clone
    // is the R4 value-owner equivalent of those shared Java references.
    let shared = g.canvas.models[slot]
        .as_ref()
        .expect("model was just published")
        .clone();
    let mut i34 = 0i32;
    while i34 < 8 {
        if i34 != i2
            && F185D[(i34.wrapping_mul(2)) as usize] == F185D[(i2.wrapping_mul(2)) as usize]
        {
            g.canvas.models[i34 as usize] = Some(shared.clone());
        }
        i34 = i34.wrapping_add(1);
    }
}

/// Read one `.mdl` body from `dis` into a [`Model`], reproducing `m97c`'s section
/// order exactly. The owner stays local until success (the R4 collapse of Java's
/// nine incrementally-published arrays); `None` enters the outer catch.
fn parse_model(g: &mut Game, i2: i32, dis: &mut ByteSource) -> Option<Model> {
    // Header: readInt() (lead+element_count), 3 magic bytes, the part/frame count.
    dis.read_int().ok()?;
    let b2 = dis.read_i8().ok()?;
    let b3 = dis.read_i8().ok()?;
    let b4 = dis.read_i8().ok()?;
    if b2 != 4 || b3 != 17 || b4 != 7 {
        return None; // Java: sets f188b[i2] = null and returns.
    }
    let i3 = dis.read_i8().ok()? as i32; // frame count (sections 1/2 outer dim)
    if i3 < 0 {
        return None; // new byte[i3][][] -> NegativeArraySizeException
    }

    // Section 1 (streams): i3 frames × 17 parts × [u8 m][m*5 bytes].
    let mut streams: Vec<Vec<Vec<i8>>> = Vec::with_capacity(i3 as usize);
    for _ in 0..i3 {
        let mut parts = Vec::with_capacity(17);
        for _ in 0..17 {
            let m = dis.read_i8().ok()? as i32;
            let len = m.wrapping_mul(5);
            parts.push(read_bytes_ordinary(dis, len)?);
        }
        streams.push(parts);
    }

    // Section 2 (attach): i3 frames × [u8 rows][rows × 68 bytes] (as 17×4).
    let mut attach: Vec<Vec<Vec<i8>>> = Vec::with_capacity(streams.len());
    for _ in 0..streams.len() {
        let rows = dis.read_i8().ok()? as i32;
        if rows < 0 {
            return None;
        }
        let mut frame_rows = Vec::with_capacity(rows as usize);
        for _ in 0..rows {
            let mut row = vec![0i8; 68];
            for p in 0..17 {
                for s in 0..4 {
                    row[(p * 4) + s] = dis.read_i8().ok()?;
                }
            }
            frame_rows.push(row);
        }
        attach.push(frame_rows);
    }

    // Section 3 (frame meta): [u8 sprite_count][sprite_count × 6 i16]; the loader
    // force-writes each record's slot 1 to -1.
    let i11 = dis.read_i8().ok()? as i32;
    if i11 < 0 {
        return None;
    }
    let meta_len = i11.wrapping_mul(6);
    if meta_len < 0 {
        return None;
    }
    let mut meta = vec![0i16; meta_len as usize];
    for i12 in 0..i11 {
        for i13 in 0..6 {
            meta[((i12 * 6) + i13) as usize] = dis.read_short().ok()?;
            meta[((i12 * 6) + 1) as usize] = -1;
        }
    }

    // Section 4 (blobs): [i32 count][count × [u8 len][len bytes]].
    let i14 = dis.read_int().ok()?;
    if i14 < 0 {
        return None;
    }
    let mut blobs: Vec<Vec<i8>> = Vec::with_capacity(i14 as usize);
    for _ in 0..i14 {
        let len = dis.read_i8().ok()? as i32;
        blobs.push(read_bytes_ordinary(dis, len)?);
    }

    // Section 5 (int matrices): [u8 count][count × [u8 rows][u8 cols][rows*cols i32]].
    let i16 = dis.read_i8().ok()? as i32;
    if i16 < 0 {
        return None;
    }
    let mut matrices: Vec<Vec<Vec<i32>>> = Vec::with_capacity(i16 as usize);
    for _ in 0..i16 {
        let rows = dis.read_i8().ok()? as i32;
        let cols = dis.read_i8().ok()? as i32;
        if rows < 0 || cols < 0 {
            return None;
        }
        let mut mat = Vec::with_capacity(rows as usize);
        for _ in 0..rows {
            let mut r = Vec::with_capacity(cols as usize);
            for _ in 0..cols {
                r.push(dis.read_int().ok()?);
            }
            mat.push(r);
        }
        matrices.push(mat);
    }

    // Section 6 (trailing): [u8 len][len bytes].
    let i22 = dis.read_i8().ok()? as i32;
    if i22 < 0 {
        return None;
    }
    let mut tail = Vec::with_capacity(i22 as usize);
    for _ in 0..i22 {
        tail.push(dis.read_i8().ok()?);
    }

    // Section 7 (payloads + regions): [i32 reserved][sprite_count × entry].
    dis.read_int().ok()?;
    ensure_sprite_index_open(g); // c.h(), once for the whole part-image loop
    let mut images: Vec<Vec<Option<gothic_me::Image>>> = Vec::with_capacity(i11 as usize);
    let mut regions: Vec<Vec<i8>> = Vec::with_capacity(i11 as usize);
    for i24 in 0..i11 {
        dis.read_int().ok()?; // per-entry reserved
        let mut length = dis.read_int().ok()?; // payload_len
        let region_len = dis.read_int().ok()?; // region_len

        // c.e(i2,i24): share an already-decoded image with any loaded model entry
        // carrying the same sprite id and the original -1 variant marker.
        if let Some(shared) = find_shared_model_image(g, i2, &meta, i24)? {
            dis.skip(length as i64);
            regions.push(read_bytes_ordinary(dis, region_len)?);
            images.push(vec![shared]);
            continue;
        }

        let s3 = meta[(i24.wrapping_mul(6).wrapping_add(1)) as usize] as i32;
        let payload = if s3 == -1 {
            if length == 0 {
                let sprite_id = meta[(i24.wrapping_mul(6)) as usize] as i32;
                if !load_png_asset(g, sprite_id) || g.canvas.loose_off_bytes.capacity() != 0 {
                    return None;
                }
                let bytes = g.canvas.loose_png_bytes.clone();
                length = bytes.len() as i32;
                bytes
            } else {
                read_bytes_ordinary(dis, length)?
            }
        } else {
            dis.skip(length as i64);
            Vec::new()
        };

        regions.push(read_bytes_ordinary(dis, region_len)?);
        if s3 == -1 {
            let image = create_image_region(&payload, 0, length).ok()?;
            images.push(vec![Some(image)]);
        } else {
            let variants = matrices.get(s3 as usize)?.len();
            images.push(vec![None; variants]);
        }
    }

    Some(Model {
        streams,
        attach,
        meta,
        blobs,
        matrices,
        tail,
        regions,
        images,
        anchors: Vec::new(),
    })
}

/// Java `new byte[len]; dis.read(buf,0,len)`: negative allocation enters the
/// catch, while an ordinary short read is ignored and leaves the unread tail zero.
fn read_bytes_ordinary(dis: &mut ByteSource, len: i32) -> Option<Vec<i8>> {
    if len < 0 {
        return None;
    }
    let mut buf = vec![0i8; len as usize];
    dis.read(&mut buf, 0, len as usize);
    Some(buf)
}

/// `c.e:(II)Z` folded into the loader: find a loaded model entry with the same
/// sprite id and both variant markers -1, then clone its immutable image handle.
/// `Some(Some(None))` is a successful share of Java null, `Some(None)` means no
/// match, and outer `None` is an array/index failure caught by `load_model`.
fn find_shared_model_image(
    g: &Game,
    target_slot: i32,
    target_meta: &[i16],
    target_image: i32,
) -> Option<Option<Option<gothic_me::Image>>> {
    let target_base = target_image.wrapping_mul(6);
    let sprite_id = *target_meta.get(target_base as usize)?;
    let target_variant = *target_meta.get(target_base.wrapping_add(1) as usize)?;
    let mut slot = 0i32;
    while slot < 8 {
        if slot != target_slot {
            if let Some(model) = g.canvas.models.get(slot as usize)?.as_ref() {
                let mut image = 0i32;
                while image < model.images.len() as i32 {
                    let base = image.wrapping_mul(6);
                    if sprite_id == *model.meta.get(base as usize)?
                        && *model.meta.get(base.wrapping_add(1) as usize)? == -1
                        && target_variant == -1
                    {
                        return Some(Some(model.images.get(image as usize)?.first()?.clone()));
                    }
                    image = image.wrapping_add(1);
                }
            }
        }
        slot = slot.wrapping_add(1);
    }
    Some(None)
}

/// The post-image region clamp. A non-multiple-of-seven region tail reaches the
/// same caught array failure as Java's `for (i < length; i += 7)` accesses.
fn clamp_model_regions(model: &mut Model) -> Option<()> {
    let mut image = 0usize;
    while image < model.images.len() {
        let first = model.images.get(image)?.first()?;
        if let Some(img) = first {
            let width = img.width();
            let height = img.height();
            let region = model.regions.get_mut(image)?;
            let mut i27 = 0usize;
            while i27 < region.len() {
                if i27.wrapping_add(4) >= region.len() {
                    return None;
                }
                if region[i27 + 1] < 0 || region[i27 + 1] as i32 >= width {
                    region[i27 + 1] = 0;
                }
                if region[i27 + 2] < 0 || region[i27 + 2] as i32 >= height {
                    region[i27 + 2] = 0;
                }
                if region[i27 + 1] as i32 + region[i27 + 3] as i32 > width {
                    region[i27 + 3] = 1;
                }
                if region[i27 + 2] as i32 + region[i27 + 4] as i32 > height {
                    region[i27 + 4] = 1;
                }
                i27 = i27.wrapping_add(7);
            }
        }
        image += 1;
    }
    Some(())
}

/// Derive `f191a`: for every frame/state/part run, box the up-to-four attached
/// sprite regions. Array failures return `None` into `load_model`'s catch.
fn derive_model_anchors(model: &Model) -> Option<Vec<Vec<Vec<Vec<i16>>>>> {
    let mut anchors: Vec<Vec<Vec<Vec<i16>>>> = Vec::with_capacity(model.attach.len());
    for i28 in 0..model.attach.len() {
        let attach_frame = model.attach.get(i28)?;
        let stream_frame = model.streams.get(i28)?;
        let mut per_state: Vec<Vec<Vec<i16>>> = Vec::with_capacity(attach_frame.len());
        for i29 in 0..attach_frame.len() {
            let attach_state = attach_frame.get(i29)?;
            let mut per_part: Vec<Vec<i16>> = Vec::with_capacity(17);
            for i30 in 0..17usize {
                let stream = stream_frame.get(i30)?;
                let runs = stream.len() / 5;
                let mut out = vec![0i16; runs * 4];
                for i31 in 0..runs {
                    let mut s4 = i16::MAX;
                    let mut s5 = i16::MIN;
                    let mut s6 = i16::MAX;
                    let mut s7 = i16::MIN;
                    for i32x in 0..4usize {
                        let b5 = *attach_state.get(i30 * 4 + i32x)?;
                        let mut i33 = *stream.get(5 * i31 + i32x + 1)? as i32;
                        if b5 != -1 {
                            let mut mirrored = false;
                            if i33 < 0 {
                                i33 = i33.wrapping_mul(-1).wrapping_sub(1);
                                mirrored = true;
                            }
                            let region = model.regions.get(b5 as usize)?;
                            let base = i33.wrapping_mul(7) as usize;
                            let mut s8 = *region.get(base + 5)? as i16;
                            let s9 = *region.get(base + 6)? as i16;
                            let s10 = *region.get(base + 3)? as i16;
                            let s11 = *region.get(base + 4)? as i16;
                            if mirrored {
                                s8 = s8.wrapping_mul(-1).wrapping_sub(s10);
                            }
                            if s4 > s8 {
                                s4 = s8;
                            }
                            if s5 < s8.wrapping_add(s10) {
                                s5 = s8.wrapping_add(s10);
                            }
                            if s6 > s9 {
                                s6 = s9;
                            }
                            if s7 < s9.wrapping_add(s11) {
                                s7 = s9.wrapping_add(s11);
                            }
                        }
                    }
                    out[i31 * 4] = s4;
                    out[i31 * 4 + 2] = s5;
                    out[i31 * 4 + 1] = s6;
                    out[i31 * 4 + 3] = s7;
                }
                per_part.push(out);
            }
            per_state.push(per_part);
        }
        anchors.push(per_state);
    }
    Some(anchors)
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
/// Both part orientations paint: the identity (`b4 >= 0`) and the mirrored one
/// (`b4 < 0`, Nokia manipulation `8192`/`FLIP_HORIZONTAL`), the mirror via the
/// shared `draw_image_flipped`. Numeric shape `[imul, iadd, imul, ishr,
/// isub, imul, imul, iadd, …]` (the `iU*5` stream index, the `b3*6` meta stride,
/// the `b4*7 + i4*s3*7` region stride, the `(col*a.i)>>12` projection).
pub fn render_model(g: &mut Game, gfx: &mut Graphics, er: EntityRef) {
    // Every direct entity access below is inside Java's catch(Exception). Columns
    // 3..8 are unconditional; a shorter synthetic/corrupt row therefore exits at
    // the first read instead of panicking in Rust.
    if entity_row(g, er).len() < 9 {
        return;
    }
    let a_i = g.world.tile_w; // a.i
    let cam_x = g.canvas.camera_x; // f166q
    let cam_y = g.canvas.camera_y; // f167c

    let (iu, ip, iq, mut ie, mut is, flags) = {
        let row = entity_row(g, er);
        (
            model_iu(row),
            model_ip(row),
            model_iq(g, row),
            model_ie(row),
            model_is(row),
            row[3],
        )
    };

    // Gate: MODEL flag + a loaded, in-range model slot.
    if (flags & 4) == 0 || iq == -1 {
        return;
    }
    // Java keeps the model tables separate from the mutable entity row. Clone
    // the collapsed Rust owner so the null-image recovery write can mutate the
    // row without holding a shared borrow of Game.
    let model = match model_of(g, iq) {
        Some(m) => m.clone(),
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
                    let packed_channel = (model.matrices.len() as i32).wrapping_add(s2 as i32);
                    if !model_channel_word_present(entity_row(g, er), packed_channel) {
                        return;
                    }
                    let v = chan_b(g, entity_row(g, er), s2 as i32);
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
                        let packed_channel = (model.matrices.len() as i32)
                            .wrapping_add(model.tail.len() as i32)
                            .wrapping_add(s4);
                        if !model_channel_word_present(entity_row(g, er), packed_channel) {
                            return;
                        }
                        let v = chan_c(g, entity_row(g, er), s4);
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
                let mut i6 = if s5 != -1 {
                    if !model_channel_word_present(entity_row(g, er), s5) {
                        return;
                    }
                    let v = chan_a(g, entity_row(g, er), s5);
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

                // Retail clamps an over-high variant to zero, probes the slot,
                // stamps the group-A channel when it is null, then probes again.
                // The setter does not load an image, but its packed-row mutation is
                // observable and later part slots read the updated channel.
                let variants = match model.images.get(b3 as usize) {
                    Some(variants) => variants,
                    None => return,
                };
                if i6 >= variants.len() as i32 {
                    i6 = 0;
                }
                if i6 < 0 || i6 as usize >= variants.len() {
                    return;
                }
                let mut img = variants[i6 as usize].clone();
                if img.is_none() {
                    if !model_channel_word_present(entity_row(g, er), s5) {
                        return;
                    }
                    chan_a_set(g, er, s5, i6);
                    img = variants[i6 as usize].clone();
                }
                let img = match img.as_ref() {
                    Some(img) => img,
                    None => return,
                };

                // Project the entity point (cols 4/5) to screen, camera-offset.
                let (i9, i10) = {
                    let row = entity_row(g, er);
                    (
                        ishr(row[4].wrapping_mul(a_i), 12).wrapping_sub(cam_x),
                        ishr(row[5].wrapping_mul(a_i), 12).wrapping_sub(cam_y),
                    )
                };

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
                    let _ = img.width();
                    let _ = img.height();
                    gfx.draw_image(
                        img,
                        i9.wrapping_add(off_x).wrapping_sub(b5),
                        i10.wrapping_add(off_y).wrapping_sub(b6),
                        TOP_LEFT,
                    );
                    gfx.set_clip(cx, cy, cw, ch);
                } else {
                    // The mirrored orientation (Nokia manipulation 8192 =
                    // FLIP_HORIZONTAL), ported against the `c.d` `by6 < 0` arm (R8).
                    // The record index base is `(-b4 - 1)*7` (vs `b4*7` for the
                    // identity arm); the clip is mirrored about the anchor to
                    // `i9 - frame_w - off_x` — exactly the sprite `c.a` case-2
                    // pattern. The pixels reverse through the shared
                    // `draw_image_flipped` horizontal mirror. Retires the D23/D38
                    // model-part flip boundary.
                    let i11 = (-b4)
                        .wrapping_sub(1)
                        .wrapping_mul(7)
                        .wrapping_add(i4.wrapping_mul(s3).wrapping_mul(7));
                    let mut i12 = i11;
                    if i11 < 0 || i12 >= rlen {
                        i12 = 0;
                    }
                    // A record needs 7 bytes from i12; a short tail ends the method
                    // (Java's try/catch → return on the OOB read).
                    if i12 < 0 || i12.wrapping_add(6) >= rlen {
                        return;
                    }
                    let i12u = i12 as usize;
                    let b5 = region[i12u + 1] as i32; // src x (n14)
                    let b6 = region[i12u + 2] as i32; // src y (by4)
                    let frame_w = region[i12u + 3] as i32; // by2
                    let frame_h = region[i12u + 4] as i32; // by
                    let off_x = region[i12u + 5] as i32;
                    let off_y = region[i12u + 6] as i32;
                    let img_w = img.width(); // n23
                    let _ = img.height();

                    // n8 = i9 - frame_w - off_x; n7 = i10 + off_y.
                    let dest_x = i9.wrapping_sub(frame_w).wrapping_sub(off_x);
                    let dest_y = i10.wrapping_add(off_y);
                    let (cx, cy, cw, ch) = (
                        gfx.clip_x(),
                        gfx.clip_y(),
                        gfx.clip_width(),
                        gfx.clip_height(),
                    );
                    gfx.clip_rect(dest_x, dest_y, frame_w, frame_h);
                    // n9 = -(img_w - src_x - frame_w); by3 = -src_y.
                    let px = dest_x
                        .wrapping_add(img_w.wrapping_sub(b5).wrapping_sub(frame_w).wrapping_neg());
                    let py = dest_y.wrapping_add(b6.wrapping_neg());
                    gfx.draw_image_flipped(img, px, py, TOP_LEFT, true, false);
                    gfx.set_clip(cx, cy, cw, ch);
                }
            }
            // A meta index out of range would throw in Java → end the method.
            _ => return,
        }
    }
}

/// Whether Java's packed-channel access can reach its backing entity word.
/// Out-of-range channels are handled by `model_channel_get/set` without touching
/// the row, while channels 0..7 require columns 9 or 10. `render_model` uses this
/// before every channel helper because its Java body catches a short-row AIOOBE.
#[inline]
fn model_channel_word_present(row: &[i32], channel: i32) -> bool {
    !(0..8).contains(&channel) || row.len() > 9 + ((channel as usize) >> 2)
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
            anchors: Vec::new(),
        }
    }

    #[test]
    fn model_image_dedup_finds_the_same_minus_one_variant_in_another_slot() {
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.models[1] = Some(one_part_model(0));
        let target_meta = vec![0, -1, 0, 0, 0, 0];

        let shared = find_shared_model_image(&g, 0, &target_meta, 0)
            .expect("valid target metadata")
            .expect("matching loaded model entry")
            .expect("the source image is resident");

        assert_eq!(shared.width(), 16);
        assert_eq!(shared.height(), 16);
        assert_eq!(count(&shared, GREEN), 16 * 16);
    }

    #[test]
    fn region_clamp_preserves_retail_failure_on_a_partial_record_tail() {
        let mut model = one_part_model(0);
        model.regions[0].push(0);
        assert!(clamp_model_regions(&mut model).is_none());
    }

    #[test]
    fn truncated_channel_bound_table_preserves_read_byte_failure() {
        // Header + zero streams/sprites/blobs/matrices, followed by a declared
        // one-byte channel-bound table whose sole readByte is missing.
        let bytes = vec![0, 0, 0, 0, 4, 17, 7, 0, 0, 0, 0, 0, 0, 0, 1];
        let mut source = ByteSource::new(bytes);
        let mut g = Game::default();

        assert!(parse_model(&mut g, 0, &mut source).is_none());
    }

    #[test]
    fn negative_shared_payload_length_skips_nothing_like_input_stream() {
        fn push_i32(bytes: &mut Vec<i8>, value: i32) {
            bytes.extend(value.to_be_bytes().map(|byte| byte as i8));
        }

        let mut bytes = Vec::new();
        push_i32(&mut bytes, 0); // header word
        bytes.extend([4, 17, 7, 0, 1]); // magic, zero frames, one sprite
        for value in [0i16, -1, 0, 0, 0, 0] {
            bytes.extend(value.to_be_bytes().map(|byte| byte as i8));
        }
        push_i32(&mut bytes, 0); // zero blobs
        bytes.extend([0, 0]); // zero matrices and channel bounds
        push_i32(&mut bytes, 0); // section-7 reserved word
        push_i32(&mut bytes, 0); // entry reserved word
        push_i32(&mut bytes, -1); // InputStream.skip(-1) must skip nothing
        push_i32(&mut bytes, 0); // empty region table

        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.models[1] = Some(one_part_model(0));
        let mut source = ByteSource::new(bytes);
        let model = parse_model(&mut g, 0, &mut source)
            .expect("a shared page accepts a negative skip count");

        assert_eq!(model.images.len(), 1);
        assert!(model.images[0][0].is_some());
        assert!(model.regions[0].is_empty());
    }

    /// A one-frame, one-state, one-part model whose part 0 slot 0 has a TWO-entry frame
    /// stream (durations `[1, 1]`) selecting region record 0 (an 8×8 green sub-rect) on
    /// stream entry `iU = 0` and record 1 (a 4×4 sub-rect) on `iU = 1` — so advancing the
    /// walk cycle paints a visibly different frame (64 px vs 16 px).
    fn two_frame_model() -> Model {
        // part 0: entry0 `[dur=1, b4=0, -1,-1,-1]`, entry1 `[dur=1, b4=1, -1,-1,-1]`.
        let mut parts: Vec<Vec<i8>> = vec![Vec::new(); 17];
        parts[0] = vec![1, 0, -1, -1, -1, 1, 1, -1, -1, -1];
        let streams = vec![parts];

        let mut attach_row = vec![-1i8; 68];
        attach_row[0] = 0; // (part 0, slot 0) → sprite 0
        let attach = vec![vec![attach_row]];

        // sprite 0 meta: s5=-1, s2=-1, s3=1, s4=-1 (no live channels).
        let meta = vec![0, -1, -1, 1, 0, -1];

        // sprite 0 regions: record 0 = 8×8 at (0,0); record 1 = 4×4 at (0,0). Record k
        // starts at byte k*7; render_model reads [ax, ay, w, h, offx, offy] from k*7+1.
        let regions = vec![vec![0i8, 0, 0, 8, 8, 0, 0, 0, 0, 0, 4, 4, 0, 0]];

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
            anchors: Vec::new(),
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
        let (mut g, er) = model_world(0x10 | 4, one_part_model(0));
        let mut fb = Image::create_mutable(240, 320);
        {
            let mut gfx = Graphics::new(&mut fb);
            render_model(&mut g, &mut gfx, er);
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
        let (mut g, er) = model_world(0x10, one_part_model(0));
        let mut fb = Image::create_mutable(240, 320);
        {
            let mut gfx = Graphics::new(&mut fb);
            render_model(&mut g, &mut gfx, er);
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

    /// R3 pixel gate for the ported model-part mirror (`b4 < 0`, Nokia
    /// FLIP_HORIZONTAL). An ASYMMETRIC page (within the 8×8 region, cols 0–3 green,
    /// 4–7 blue) makes the horizontal flip observable: the identity part paints
    /// green|blue at the projected anchor; the mirrored part paints blue|green,
    /// mirrored about the anchor (a different x). Both located by SCANNING the
    /// framebuffer — never by trusting the port's placement formula.
    #[test]
    fn render_model_paints_the_mirrored_part() {
        const BLUE: u32 = 0xFF00_00FF;

        // An asymmetric 16×16 page; only the 8×8 region (cols/rows 0–7) is drawn.
        let mut px = vec![0u32; 16 * 16];
        for (i, p) in px.iter_mut().enumerate() {
            let (x, y) = (i % 16, i / 16);
            if x < 8 && y < 8 {
                *p = if x < 4 { GREEN } else { BLUE };
            }
        }
        let page = Image::from_argb(16, 16, px);
        let make = |b4: i8| {
            let mut m = one_part_model(b4);
            m.images = vec![vec![Some(page.clone())]];
            m
        };

        // The bounding box of painted (non-background) pixels, found without
        // trusting the port's destination formula.
        fn painted_bbox(fb: &Image) -> (i32, i32, i32, i32) {
            let (mut minx, mut miny, mut maxx, mut maxy) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
            for y in 0..fb.height() {
                for x in 0..fb.width() {
                    if fb.get(x, y) != Some(WHITE) {
                        minx = minx.min(x);
                        miny = miny.min(y);
                        maxx = maxx.max(x);
                        maxy = maxy.max(y);
                    }
                }
            }
            (minx, miny, maxx - minx + 1, maxy - miny + 1)
        }

        let render = |b4: i8| -> Image {
            let (mut g, er) = model_world(0x10 | 4, make(b4));
            let mut fb = Image::create_mutable(240, 320);
            {
                let mut gfx = Graphics::new(&mut fb);
                render_model(&mut g, &mut gfx, er);
            }
            fb
        };

        // Identity part: 8×8, left half green, right half blue.
        let id = render(0);
        let (ix, iy, iw, ih) = painted_bbox(&id);
        assert_eq!((iw, ih), (8, 8), "identity part is not an 8×8 frame");
        assert_eq!(id.get(ix, iy), Some(GREEN), "identity col 0 must be green");
        assert_eq!(
            id.get(ix + 7, iy),
            Some(BLUE),
            "identity col 7 must be blue"
        );

        // Mirrored part: 8×8, columns REVERSED (left blue, right green), placed
        // mirror-about-anchor one frame-width LEFT of the identity frame.
        let mir = render(-1);
        let (mx, my, mw, mh) = painted_bbox(&mir);
        assert_eq!((mw, mh), (8, 8), "mirrored part is not an 8×8 frame");
        assert_eq!(mir.get(mx, my), Some(BLUE), "mirror col 0 must be blue");
        assert_eq!(
            mir.get(mx + 7, my),
            Some(GREEN),
            "mirror col 7 must be green"
        );
        assert_eq!(
            mx,
            ix - 8,
            "mirror must sit one frame-width left of identity"
        );
        assert_eq!(my, iy, "mirror keeps the identity row");

        // Every mirror pixel is the horizontal reverse of the identity frame.
        for c in 0..8 {
            for r in 0..8 {
                assert_eq!(
                    mir.get(mx + c, my + r),
                    id.get(ix + (7 - c), iy + r),
                    "mirror[{c}][{r}] must equal identity[{}][{r}]",
                    7 - c
                );
            }
        }
    }

    #[test]
    fn render_model_clamps_an_over_high_image_variant_to_zero() {
        let mut model = one_part_model(0);
        model.meta[1] = 0; // sprite-0 variant comes from group-A channel 0
        model.matrices = vec![vec![Vec::new(), Vec::new()]]; // values 0 and 1 valid
        let (mut g, er) = model_world(0x10 | 4, model);
        g.canvas.placement_objects[0][9] = 1; // selected variant 1; only variant 0 exists

        let mut fb = Image::create_mutable(240, 320);
        {
            let mut gfx = Graphics::new(&mut fb);
            render_model(&mut g, &mut gfx, er);
        }

        assert!(
            count(&fb, GREEN) > 0,
            "retail clamps an over-high model image variant back to variant zero"
        );
        assert_eq!(
            g.canvas.placement_objects[0][9] & 0xFF,
            1,
            "a resident clamped variant does not rewrite the source channel"
        );
    }

    #[test]
    fn render_model_null_variant_stamps_the_group_a_channel_before_returning() {
        let mut model = one_part_model(0);
        model.meta[1] = 0; // sprite-0 variant comes from group-A channel 0
        model.matrices = vec![vec![Vec::new()]]; // only channel value 0 is valid
        model.images[0][0] = None;
        let (mut g, er) = model_world(0x10 | 4, model);
        g.canvas.placement_objects[0][9] = 5; // invalid -> model_channel_a returns -1 -> i6=0

        let mut fb = Image::create_mutable(240, 320);
        {
            let mut gfx = Graphics::new(&mut fb);
            render_model(&mut g, &mut gfx, er);
        }

        assert_eq!(
            g.canvas.placement_objects[0][9] & 0xFF,
            0,
            "the first null probe must execute retail's set_model_channel_a write"
        );
        assert_eq!(count(&fb, GREEN), 0, "the second null probe returns");
    }

    #[test]
    fn render_model_short_entity_row_returns_like_the_java_catch() {
        let (mut g, er) = model_world(0x10 | 4, one_part_model(0));
        g.canvas.placement_objects[0].truncate(8);
        let mut fb = Image::create_mutable(240, 320);
        let mut gfx = Graphics::new(&mut fb);

        render_model(&mut g, &mut gfx, er);

        assert_eq!(count(&fb, WHITE), 240 * 320);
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

    /// THE HEADLINE (hermetic): a model-bound character advances its WALK CYCLE across
    /// ticks — [`advance_model_anim`] steps the stream-entry index `iU` (`col7` low) that
    /// [`render_model`] consumes, so the painted frame changes between poses. R3: the
    /// no-step control proves the frame change is caused by the stepper (a static pose
    /// paints the same frame forever), and stepping advances `iU` 0 → 1.
    #[test]
    fn walking_character_animates_the_walk_cycle() {
        // Render helper: paint the entity's current model pose and count green pixels.
        fn frame_pixels(g: &mut Game, er: EntityRef) -> usize {
            let mut fb = Image::create_mutable(240, 320);
            {
                let mut gfx = Graphics::new(&mut fb);
                render_model(g, &mut gfx, er);
            }
            count(&fb, GREEN)
        }

        // --- control: a character that never steps its anim paints the SAME frame ---
        {
            let (mut g, er) = model_world(0x10 | 4, two_frame_model());
            let a = frame_pixels(&mut g, er);
            let b = frame_pixels(&mut g, er);
            assert_eq!(a, 64, "the iU=0 pose paints the 8×8 (64 px) frame");
            assert_eq!(a, b, "without stepping, the painted frame must not change");
        }

        // --- the walk: stepping the anim advances iU and changes the painted frame ---
        let (mut g, er) = model_world(0x10 | 4, two_frame_model());
        assert_eq!(
            g.canvas.placement_objects[0][7] & 0xFFFF,
            0,
            "starts at iU=0"
        );
        let before = frame_pixels(&mut g, er);
        assert_eq!(before, 64, "the walk starts on the iU=0 (8×8) pose");

        // Advance the walk cycle each tick until iU leaves 0 (the durations [1,1] flip it
        // to 1 by the second tick). advance_model_anim is the c.a([IZ)Z sim stepper.
        let mut ticks = 0;
        while (g.canvas.placement_objects[0][7] & 0xFFFF) == 0 && ticks < 8 {
            advance_model_anim(&g.canvas.models, &mut g.canvas.placement_objects[0], true);
            ticks += 1;
        }
        assert_eq!(
            g.canvas.placement_objects[0][7] & 0xFFFF,
            1,
            "the stepper must advance iU to the next walk frame (col7 low = 1)"
        );

        let after = frame_pixels(&mut g, er);
        assert_eq!(after, 16, "the iU=1 pose paints the 4×4 (16 px) frame");
        assert_ne!(
            before, after,
            "the rendered walk frame must CHANGE as the stepper advances the cycle"
        );
    }

    /// `init_model_entity` (the `c.e` spawn-init MODEL tail) binds the model slot from the
    /// def, seeds the frame/state, and writes the group-A variant channels — hermetically
    /// (no `_originals`). This locks the ported spawn-init the real build now runs.
    #[test]
    fn init_model_entity_binds_the_slot_and_writes_channels() {
        use crate::game::EntitySource;

        // A model at slot 0 with one channel-group-A matrix (so h() == 1 and the two
        // chan_a writes land) plus a minimal renderable part.
        let mut parts: Vec<Vec<i8>> = vec![Vec::new(); 17];
        parts[0] = vec![1, 0, -1, -1, -1];
        let mut attach_row = vec![-1i8; 68];
        attach_row[0] = 0;
        let model = Model {
            streams: vec![parts],
            attach: vec![vec![attach_row]],
            meta: vec![0, -1, -1, 1, 0, -1],
            blobs: Vec::new(),
            matrices: vec![vec![vec![0i32]]], // h() == 1
            tail: Vec::new(),                 // j() == 0 ⇒ chan_b skipped
            regions: vec![vec![0i8, 0, 0, 8, 8, 0, 0]],
            images: vec![vec![Some(Image::from_argb(16, 16, vec![GREEN; 256]))]],
            anchors: Vec::new(),
        };

        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.models[0] = Some(model); // pre-placed ⇒ set_model won't try to load.

        // A creature row (col3 = 0x20 | 4). The def selects slot 0 via (1 + def[1].lo) -
        // 134 = 0 ⇒ def[1].lo = 133; def[1].hi = 7 (→ channel 0); def[4].0 = 5 (→ channel 1).
        let mut row = vec![0i32; 32];
        row[3] = 0x20 | 4;
        g.canvas.npc_entities = vec![row];
        let er = EntityRef {
            src: EntitySource::Npc,
            row: 0,
        };
        let mut def = vec![0i32; 32];
        def[1] = (133 & 0xFFFF) | (7 << 16); // s3 = 133 → slot 0; s4 = 7
        def[4] = 5; // b2 = 5, b3 = 0, i8 = 0

        init_model_entity(&mut g, er, &def);

        let out = &g.canvas.npc_entities[0];
        assert_eq!(
            (out[7] & MASK_HI) >> 16,
            0,
            "the model slot iQ was not bound to 0"
        );
        assert_eq!(out[8] & 0xFFFF, 0, "iE (frame) seeded to 0");
        assert_eq!((out[8] & MASK_HI) >> 16, 0, "iS (state) seeded to 0");
        assert_eq!(out[9] & 0xFF, 7, "group-A channel 0 = def[1].hi (s4)");
        assert_eq!((out[9] >> 8) & 0xFF, 5, "group-A channel 1 = def[4].0 (b2)");

        // A model-less creature (col3 & 4 clear): init binds nothing.
        g.canvas.npc_entities[0] = vec![0i32; 32];
        g.canvas.npc_entities[0][3] = 0x20;
        init_model_entity(&mut g, er, &def);
        assert_eq!(
            g.canvas.npc_entities[0][7], 0,
            "an off-model creature binds no model slot"
        );
    }

    #[test]
    fn distinct_npc_descriptors_bind_distinct_in_world_model_slots() {
        use crate::game::{EntitySource, Model};

        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.models[0] = Some(Model::default());
        g.canvas.models[1] = Some(Model::default());

        let mut def0 = vec![0i32; 30];
        def0[0] = 700; // identity marker/name
        def0[1] = 133; // (1 + 133) - 134 = model slot 0
        def0[4] = -1;
        let mut def1 = vec![0i32; 30];
        def1[0] = 701;
        def1[1] = 134; // model slot 1
        def1[4] = -1;
        g.canvas.npc_defs = vec![def0, def1];

        g.canvas.npc_entities = (0..2)
            .map(|def_index| {
                let mut row = vec![0i32; 32];
                row[3] = 0x20 | 4; // creature + composed-model flags
                row[11] = def_index;
                row
            })
            .collect();

        for row in 0..2 {
            let er = EntityRef {
                src: EntitySource::Npc,
                row,
            };
            let descriptor = crate::world::entity_descriptor(&g, &g.canvas.npc_entities[row])
                .expect("NPC descriptor")
                .clone();
            assert_eq!(descriptor[0], 700 + row as i32);
            init_model_entity(&mut g, er, &descriptor);
        }

        assert_eq!((g.canvas.npc_entities[0][7] & MASK_HI) >> 16, 0);
        assert_eq!((g.canvas.npc_entities[1][7] & MASK_HI) >> 16, 1);
        assert_ne!(
            g.canvas.npc_entities[0][7] & MASK_HI,
            g.canvas.npc_entities[1][7] & MASK_HI,
            "the descriptor row[11] chain collapsed two NPCs onto one model"
        );
    }

    #[test]
    fn advance_model_anim_is_a_noop_off_model() {
        // A model-less row (col3 & 4 clear): the stepper returns true (end reached) and
        // must not touch col6/col7 (the iQ/iP guard fires before any write).
        let mut row = vec![0i32; 12];
        row[3] = 0x20; // model flag clear
        row[6] = 3 | (7 << 16);
        row[7] = 9 | (2 << 16);
        let saved = row.clone();
        let models: Vec<Option<Model>> = vec![None];
        let end = advance_model_anim(&models, &mut row, true);
        assert!(
            end,
            "off-model advance reports end-of-cycle (Java `return true`)"
        );
        assert_eq!(row, saved, "off-model advance must not mutate the row");
    }

    #[test]
    fn weapon_anim_select_sets_and_clamps_the_model_frame_and_state() {
        let mut g = Game::default();
        g.canvas.models = vec![None; 8];
        g.canvas.models[0] = Some(Model {
            streams: vec![Vec::new(); 4],
            attach: vec![vec![Vec::new(), Vec::new()]; 4],
            ..Model::default()
        });
        let mut npc = vec![0i32; 32];
        npc[3] = 4;
        npc[7] = 0; // model slot 0 in the high half
        g.canvas.npc_entities = vec![npc];

        let mut weapon = vec![0i32; 17];
        weapon[15] = 2; // F187A[0][3] -> frame 3
        weapon[16] = 1;
        weapon_anim_select(&mut g, 0, Some(&weapon));
        assert_eq!(g.canvas.npc_entities[0][8] & 0xFFFF, 3);
        assert_eq!((g.canvas.npc_entities[0][8] & MASK_HI) >> 16, 1);

        weapon[16] = 2; // state_count is 2, and retail clamps on >=
        weapon_anim_select(&mut g, 0, Some(&weapon));
        assert_eq!((g.canvas.npc_entities[0][8] & MASK_HI) >> 16, 0);
    }

    #[test]
    fn update_player_pose_tracks_weapon_and_spell_pages() {
        let mut g = Game::default();
        g.canvas.models = vec![None; 8];
        g.canvas.models[0] = Some(Model {
            streams: vec![Vec::new(); 6],
            attach: vec![vec![Vec::new(), Vec::new()]; 6],
            ..Model::default()
        });
        g.canvas.player_state = vec![0i32; 55];
        g.canvas.player_state[3] = 4;
        g.canvas.player_state[7] = 0;
        g.canvas.player_state[42] = 0;
        g.canvas.player_state[45] = -1;
        g.canvas.inventory = vec![vec![vec![0i32; 17]; 15]; 6];
        g.canvas.inventory[0][0][3] = 64;
        g.canvas.inventory[0][0][4] = 0;
        g.canvas.def_e = vec![vec![0i32; 17]];
        g.canvas.def_e[0][15] = 2;
        g.canvas.def_e[0][16] = 1;

        update_player_pose(&mut g);
        assert_eq!(g.canvas.player_state[8] & 0xFFFF, 3);
        assert_eq!((g.canvas.player_state[8] & MASK_HI) >> 16, 1);

        g.canvas.player_state[45] = 0;
        update_player_pose(&mut g);
        assert_eq!(g.canvas.player_state[8] & 0xFFFF, 2);
        assert_eq!((g.canvas.player_state[8] & MASK_HI) >> 16, 0);

        g.canvas.player_state[45] = -1;
        g.canvas.player_state[42] = -1;
        update_player_pose(&mut g);
        assert_eq!(g.canvas.player_state[8] & 0xFFFF, 0);
        assert_eq!((g.canvas.player_state[8] & MASK_HI) >> 16, 0);
    }
}

#[cfg(test)]
mod anchor_tests {
    use super::*;
    use crate::class_init::class_init_all;
    use crate::game::{Game, Model};

    fn model_with_anchors() -> Model {
        // One frame, one state, part 4 carrying one run with the box [3, -20, 11, -4].
        let mut per_part: Vec<Vec<i16>> = vec![Vec::new(); 17];
        per_part[4] = vec![3, -20, 11, -4];
        Model {
            streams: Vec::new(),
            attach: Vec::new(),
            meta: Vec::new(),
            blobs: Vec::new(),
            matrices: Vec::new(),
            tail: Vec::new(),
            regions: Vec::new(),
            images: Vec::new(),
            anchors: vec![vec![per_part]],
        }
    }

    #[test]
    fn mascot_frame_anchor_remaps_clamps_and_pins() {
        // Batch 8 (m96a): with z2 the part remaps through F186A (0 -> 4) and the
        // run pins to 0; the out-of-range frame/state clamp to 0; a non-model row
        // yields None; an unloaded slot yields None.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.models[0] = Some(model_with_anchors());
        let mut row = vec![0i32; 12];
        row[3] = 4; // a model entity
        row[7] = 0; // iU 0 LOW (ignored under z2) | iQ slot 0 HIGH
        row[8] = 5 | (9 << 16); // iE = 5, iS = 9 — both clamp to 0
        row[6] = 0; // iP = 0 — remaps to 4 under z2
        let a = mascot_frame_anchor(&g, &row, true).expect("the anchor resolves");
        assert_eq!(a, [3, -20, 11, -4], "the remapped part-4 run-0 box");

        let mut plain = row.clone();
        plain[3] = 0; // not a model entity
        assert!(mascot_frame_anchor(&g, &plain, true).is_none());

        g.canvas.models[0] = None; // unloaded slot
        assert!(mascot_frame_anchor(&g, &row, true).is_none());
    }

    #[test]
    fn ring_effect_height_uses_the_mascot_anchor_on_a_model_target() {
        // The kind-14 ring's height for a MODEL target is -(anchor[1] << 12) / a.i
        // (the batch-8 wire; formerly a boundary).
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.models[0] = Some(model_with_anchors());
        g.world.tile_w = 16;
        g.world.dim0 = 8;
        g.world.dim1 = 8;
        g.world.entity_spatial_grid = vec![vec![-1i32; 8]; 8];
        g.canvas.player_state = vec![0i32; 56];
        g.canvas.player_state[3] = 0x10 | 4; // the player as a model entity
        g.canvas.player_state[7] = 0; // slot 0, iU 0
        g.canvas.player_state[8] = 0;
        g.canvas.player_state[6] = 0; // part 0 -> remap 4
        g.world.entities = vec![crate::world::PLAYER];
        crate::world::build_table_o(&mut g);
        crate::canvas::spawn_ring_effect(&mut g, 100, 200, 0);
        let h = g
            .canvas
            .table_o
            .iter()
            .find(|r| r[11] == 14 && (r[3] & 0x10000) == 0)
            .expect("the ring row spawned")[6];
        // anchor[1] = -20 -> -((-20) << 12) / 16 = 5120.
        assert_eq!(h, 5120, "the Mascot-anchor ring height");
    }
}
