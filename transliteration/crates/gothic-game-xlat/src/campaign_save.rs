//! `c` campaign save/load — the SAVE-GAME round trip that persists a whole
//! campaign into (and restores it out of) one MIDP RMS slot.
//!
//! Implementation #1: strict transliteration. Provably the same program as the
//! recovered Java, NOT idiomatic Rust — do not refactor (docs/TRANSLITERATION.md).
//!
//! Source: class `c` (the game canvas), three methods —
//!   * `save_game`      (`c.e:(I)Z`, jadx `m133e`) — serialize to slot `n`.
//!   * `load_game`      (`c.d:(I)Z`, jadx `m134d`) — restore from slot `n`.
//!   * `save_slot_exists`   (`c.o:(I)Z`) — a bare delegate to `HG.c:(I)Z`.
//!
//! (`c.ac:()V`, the two-slot timestamp PEEK, is [`crate::canvas::load_save_times`].)
//!
//! These drive the `HG` RMS transport primitives ([`crate::shell_serialization`]):
//! `begin_save_buffer`/`write_int_array`/`flush_save_buffer` on save and
//! `begin_load_buffer`/`read_int_array` on load, plus a raw 8-byte `writeLong`/
//! `readLong` timestamp at the head of the record.
//!
//! ## The save wire (exact field order, from the `c.e`/`c.d` bytecode, R5/R8)
//!
//! The obfuscated single-letter fields collide by descriptor; the identities
//! below are resolved from the `.class` constant pool (`javap -c c`) and jadx's
//! disambiguated names, NOT the CFR letters:
//!
//! | # | wire element                    | obf `(name:desc)` | jadx    | owner ([`Game`]) |
//! |---|---------------------------------|-------------------|---------|------------------|
//! | 0 | `long` timestamp (write-only)   | `c.d:J`/`c.a:J`   | f265d / f266a | `save_time_slot3` / `save_time_slot2` |
//! | 1 | `int[]`                         | `c.w:[I`          | w       | `player_state` |
//! | 2 | `int[]`                         | `c.D:[I`          | D       | `progress_mask_d` |
//! | 3 | `int[]`                         | `c.n:[I`          | f124n   | `level_bitmask_n` |
//! | 4 | `int[]`                         | `c.O:[I`          | O       | `level_bitmask_o` |
//! | 5 | `int[]`                         | `c.K:[I`          | K       | `level_bitmask_k` |
//! | 6 | `int[]`                         | `c.s:[I`          | f125s   | `enemies_killed_mask` |
//! | 7 | `int[]`                         | `c.t:[I`          | t       | `level_bitmask_t` |
//! | 8 | `int[]`                         | `c.M:[I`          | M       | `level_bitmask_m` |
//! | 9 | `int[]`                         | `c.J:[I`          | J       | `level_bitmask_j` |
//! |10 | `int[]`                         | `c.p:[I`          | f126p   | `level_bitmask_p` |
//! |11 | `int[6][15]` of `int[]`         | `c.a:[[[I`        | f111a   | `inventory` |
//! |12 | `int[19]` of `int[]`           | `c.s:[[I`         | s       | `quest_table` |
//!
//! Each `int[]` element is `writeShort(len)` then `len` × `writeInt` (`HG.a:([I)V`).
//! The timestamp is DISCARDED on load (`c.d` reads and `pop2`s it), so it never
//! round-trips through a restore — only `c.ac` reads it back (for the menu clock).
//!
//! R5: this is the campaign's WHOLE persistent surface riding one wire — the
//! player record, the per-level progress/kill bitmasks, the six-category
//! inventory, and the quest table. Transient/session UI state (message-box resume,
//! camera, input flags) is deliberately NOT on the wire — the original does not
//! write it, and it is reconstructed on load.
//!
//! Numeric shape (R8), from the bytecode: `c.e:(I)Z` =
//! `[i2s, iand, i2s, ishl, iand, ior, iinc, iinc, iinc]` (the `w[11] == -1` spawn
//! fix-up packs `b[0][3]`/`b[0][4]` into `w[0]`, then three loop counters);
//! `c.d:(I)Z` = `[iinc, iinc, iinc]` (the three loop counters only); `c.o:(I)Z` =
//! `[]`.

use crate::canvas::clear_serialization_streams;
use crate::game::Game;
use crate::shell_serialization::{
    begin_load_buffer, begin_save_buffer, flush_save_buffer, read_int_array, save_slot_openable,
    write_int_array,
};
use gothic_jvm::{ishl, Clock, JavaError};

/// `c.o:(I)Z` — `save_slot_exists`. A bare delegate to `HG.c:(I)Z`
/// ([`save_slot_openable`]): true when the slot's record store opens (it exists).
/// Numeric shape `[]`.
pub fn save_slot_exists(g: &mut Game, slot: i32) -> bool {
    save_slot_openable(g, slot) // return HG.c(n)
}

/// `c.e:(I)Z` — `save_game`. Serialize the whole campaign into save slot
/// `slot`'s RMS record and return whether it committed. Slot 3 is the autosave
/// (its timestamp is `c.d:J`); every other slot uses `c.a:J`.
///
/// The Java body is one `try { … } catch (Exception)`; BOTH arms null the four
/// serialization stream handles ([`clear_serialization_streams`]) and the method
/// returns `true` on the try tail, `false` from the catch. Every array access in
/// the try can throw into that catch: the `w[11]` guard/store, the spawn fix-up's
/// `b[0][3]`/`b[0][4]`, and the `a[i3][i4]`/`s[i5]` loop loads — a short table
/// (e.g. restored from a malformed record) is the caught array-index exception →
/// `false`, never a panic. The `ByteArrayOutputStream` writes cannot raise
/// `IOException`.
pub fn save_game(g: &mut Game, slot: i32, clock: &dyn Clock) -> bool {
    let result = save_game_inner(g, slot, clock);
    // try tail AND catch: HG.f1a = f2a = f3a = f4a = null.
    clear_serialization_streams(g);
    result.is_ok()
}

fn save_game_inner(g: &mut Game, slot: i32, clock: &dyn Clock) -> Result<(), JavaError> {
    begin_save_buffer(g); // HG.m()

    // if (n == 3) { d = now; f2a.writeLong(d); } else { a = now; f2a.writeLong(a); }
    if slot == 3 {
        g.canvas.save_time_slot3 = clock.current_time_millis();
        write_timestamp(g, g.canvas.save_time_slot3);
    } else {
        g.canvas.save_time_slot2 = clock.current_time_millis();
        write_timestamp(g, g.canvas.save_time_slot2);
    }

    // if (w[11] == -1) { w[11] = 0; w[0] = ((short)b[0][3] & 0xFFFF)
    //                                     | ((short)b[0][4] << 16 & 0xFFFF0000); }
    // The spawn fix-up: pack the first placement blob's tile coords into w[0] when
    // the record has not been positioned yet. `b` is `c.b:[[B` (placement_blobs).
    // The `w[11]` iaload itself throws into the whole-body catch when
    // `player_state` is short (crosswalk finding G-1): checked access, no panic.
    let ps_len = g.canvas.player_state.len() as i32;
    let w11 = *g
        .canvas
        .player_state
        .get(11)
        .ok_or(JavaError::ArrayIndexOutOfBounds {
            index: 11,
            length: ps_len,
        })?;
    if w11 == -1 {
        // Java stores w[11] = 0 BEFORE reading the placement blob, so a failing
        // b[0] access leaves the cleared marker behind (partial write, faithful).
        g.canvas.player_state[11] = 0;
        let plen = g.canvas.placement_blobs.len() as i32;
        let row0 = g
            .canvas
            .placement_blobs
            .first()
            .ok_or(JavaError::ArrayIndexOutOfBounds {
                index: 0,
                length: plen,
            })?;
        let rlen = row0.len() as i32;
        // baload sign-extends the byte to int; i2s narrows to short (identity for
        // a byte value). Kept explicit to mirror the bytecode's i2s.
        let b03 = *row0.get(3).ok_or(JavaError::ArrayIndexOutOfBounds {
            index: 3,
            length: rlen,
        })? as i32;
        let b04 = *row0.get(4).ok_or(JavaError::ArrayIndexOutOfBounds {
            index: 4,
            length: rlen,
        })? as i32;
        g.canvas.player_state[0] = ((b03 as i16 as i32) & 0xFFFF)
            | (ishl(b04 as i16 as i32, 16) & (0xFFFF_0000u32 as i32));
    }

    // The ten int[] tables, in bytecode order (HG.a:([I)V each).
    write_owner_int_array(g, |g| &g.canvas.player_state); // w:[I
    write_owner_int_array(g, |g| &g.canvas.progress_mask_d); // D:[I
    write_owner_int_array(g, |g| &g.canvas.level_bitmask_n); // n:[I
    write_owner_int_array(g, |g| &g.canvas.level_bitmask_o); // O:[I
    write_owner_int_array(g, |g| &g.canvas.level_bitmask_k); // K:[I
    write_owner_int_array(g, |g| &g.canvas.enemies_killed_mask); // s:[I
    write_owner_int_array(g, |g| &g.canvas.level_bitmask_t); // t:[I
    write_owner_int_array(g, |g| &g.canvas.level_bitmask_m); // M:[I
    write_owner_int_array(g, |g| &g.canvas.level_bitmask_j); // J:[I
    write_owner_int_array(g, |g| &g.canvas.level_bitmask_p); // p:[I

    // for (i3 = 0; i3 < 6; i3++) for (i4 = 0; i4 < 15; i4++) HG.a(a[i3][i4]);
    // The a[i3]/a[i3][i4] aaloads throw into the whole-body catch when the
    // inventory is short (crosswalk finding G-2): checked access, no panic.
    for i3 in 0..6usize {
        for i4 in 0..15usize {
            let cats = g.canvas.inventory.len() as i32;
            let cat = g
                .canvas
                .inventory
                .get(i3)
                .ok_or(JavaError::ArrayIndexOutOfBounds {
                    index: i3 as i32,
                    length: cats,
                })?;
            let slots = cat.len() as i32;
            let row = cat
                .get(i4)
                .ok_or(JavaError::ArrayIndexOutOfBounds {
                    index: i4 as i32,
                    length: slots,
                })?
                .clone(); // a:[[[I
            write_int_array(g, &row);
        }
    }

    // for (i5 = 0; i5 < 19; i5++) HG.a(s[i5]);
    // The s[i5] aaload throws into the whole-body catch when the quest table is
    // short (crosswalk finding G-2): checked access, no panic.
    for i5 in 0..19usize {
        let quests = g.canvas.quest_table.len() as i32;
        let row = g
            .canvas
            .quest_table
            .get(i5)
            .ok_or(JavaError::ArrayIndexOutOfBounds {
                index: i5 as i32,
                length: quests,
            })?
            .clone(); // s:[[I
        write_int_array(g, &row);
    }

    flush_save_buffer(g, slot); // HG.e(n)
    Ok(())
}

/// `c.d:(I)Z` — `load_game`. Restore the campaign from save slot `slot`'s RMS
/// record over the same owners, in the same order, `save_game` wrote them.
/// Returns whether the restore completed.
///
/// Faithful to the Java: it early-returns `false` when the slot store does not
/// open ([`save_slot_exists`]); otherwise a `try { … } catch (Exception)` reads
/// the record. The reads assign to their owners AS THEY GO, so a malformed record
/// (a short read → `read_int_array` EOF, or a null load stream) leaves the
/// already-read owners overwritten and returns `false` — the original's behavior,
/// NOT a clamp (R10). It never panics on bad persisted bytes.
pub fn load_game(g: &mut Game, slot: i32) -> bool {
    if !save_slot_exists(g, slot) {
        return false; // if (!o(n)) return false;
    }
    let result = load_game_inner(g, slot);
    // try tail AND catch: HG.f1a = f2a = f3a = f4a = null.
    clear_serialization_streams(g);
    result.is_ok()
}

fn load_game_inner(g: &mut Game, slot: i32) -> Result<(), JavaError> {
    begin_load_buffer(g, slot); // HG.h(n)

    // HG.f4a.readLong(); (discarded) — a null load stream (missing record) NPEs.
    g.shell
        .load_buffer
        .as_mut()
        .ok_or(JavaError::NullPointer)?
        .read_long()?;

    // The ten int[] tables, in bytecode order (HG.b:()[I each).
    g.canvas.player_state = read_int_array(g)?; // w
    g.canvas.progress_mask_d = read_int_array(g)?; // D
    g.canvas.level_bitmask_n = read_int_array(g)?; // n
    g.canvas.level_bitmask_o = read_int_array(g)?; // O
    g.canvas.level_bitmask_k = read_int_array(g)?; // K
    g.canvas.enemies_killed_mask = read_int_array(g)?; // s
    g.canvas.level_bitmask_t = read_int_array(g)?; // t
    g.canvas.level_bitmask_m = read_int_array(g)?; // M
    g.canvas.level_bitmask_j = read_int_array(g)?; // J
    g.canvas.level_bitmask_p = read_int_array(g)?; // p

    // a = new int[6][15][]; for i3<6 for i4<15 a[i3][i4] = HG.b();
    g.canvas.inventory = vec![vec![Vec::<i32>::new(); 15]; 6];
    for i3 in 0..6usize {
        for i4 in 0..15usize {
            let row = read_int_array(g)?;
            g.canvas.inventory[i3][i4] = row;
        }
    }

    // s = new int[19][]; for i5<19 s[i5] = HG.b();
    g.canvas.quest_table = vec![Vec::<i32>::new(); 19];
    for i5 in 0..19usize {
        let row = read_int_array(g)?;
        g.canvas.quest_table[i5] = row;
    }

    Ok(())
}

/// `HG.f2a.writeLong(v)` — the 8-byte big-endian timestamp at the head of the
/// record. `f2a` is non-null after `begin_save_buffer` (`HG.m()`), so a `None`
/// here is a real transliteration bug, not the caught save-path exception.
fn write_timestamp(g: &mut Game, v: i64) {
    g.shell
        .save_buffer
        .as_mut()
        .expect("write_timestamp: save_out must be wired by begin_save_buffer")
        .write_long(v);
}

/// `HG.a(field)` — clone the owner `int[]` out from under the `&mut Game` the
/// write primitive needs, then serialize it. A behaviorally-transparent clone (the
/// wire bytes are identical); the strict path is [`write_int_array`].
fn write_owner_int_array(g: &mut Game, pick: impl Fn(&Game) -> &Vec<i32>) {
    let row = pick(g).clone();
    write_int_array(g, &row);
}
