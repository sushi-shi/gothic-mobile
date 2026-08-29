//! `HG` save/load serialization — the RMS record layer and the `DataOutput`/
//! `DataInput`-over-`ByteArray` primitives the whole save payload flows through.
//!
//! Implementation #1: strict transliteration. Provably the same program as the
//! recovered Java, NOT idiomatic Rust — do not refactor (docs/TRANSLITERATION.md).
//! Source: class `HG` (GameShell): `save_slot_openable` (`c:(I)Z`),
//! `delete_save_slot` (`d:(I)V`), `read_save_record` (`a:(I)[B`),
//! `write_save_record` (`a:(I[B)I`), `begin_save_buffer` (`m:()V`),
//! `flush_save_buffer` (`e:(I)V`), `begin_load_buffer` (`h:(I)V`),
//! `read_int_array` (`b:()[I`), `write_int_array` (`a:([I)V`) — jadx lines
//! 530-660. Numeric shapes (R8): `write_save_record` = [imul] (`len*2`),
//! `read_int_array`/`write_int_array` = [iinc] (loop counters only).

use crate::game::Game;
use crate::jio::{ByteSink, ByteSource};
use gothic_jvm::JavaError;

fn store_name(slot: i32) -> String {
    // new StringBuffer().append("RECSTR").append(slot).toString()
    format!("RECSTR{slot}")
}

// --- ByteArray stream serialization primitives -----------------------------

/// `HG.b:()[I` — `read_int_array`. `readShort` length then that many `readInt`
/// from `load_in`. The save-deserialization primitive. EOF raises
/// `JavaError::Io` (the original's `throws IOException`); a null `load_in` raises
/// `NullPointer`.
pub fn read_int_array(g: &mut Game) -> Result<Vec<i32>, JavaError> {
    let src = g.shell.load_buffer.as_mut().ok_or(JavaError::NullPointer)?;
    // new int[f4a.readShort()]
    let len = src.read_short()? as i32;
    if len < 0 {
        // Java `new int[<0]` throws NegativeArraySizeException (unchecked).
        return Err(JavaError::IllegalArgument("NegativeArraySizeException"));
    }
    let mut arr = Vec::with_capacity(len as usize);
    for _ in 0..len {
        arr.push(src.read_int()?);
    }
    Ok(arr)
}

/// `HG.a:([I)V` — `write_int_array`. `writeShort` length then `writeInt` each,
/// through `save_out` into `save_buffer`. The save-serialization primitive. A
/// `ByteArrayOutputStream` cannot raise `IOException`, so the original's
/// `throws`/`catch` is inert; a null `save_out` (no `begin_save_buffer`) would
/// NPE — faithful as a panic.
pub fn write_int_array(g: &mut Game, arr: &[i32]) {
    let sink = g
        .shell
        .save_buffer
        .as_mut()
        .expect("write_int_array: save_out must be wired by begin_save_buffer");
    sink.write_short(arr.len() as i32);
    for &v in arr {
        sink.write_int(v);
    }
}

/// `HG.m:()V` — `begin_save_buffer`. Create or reset `save_buffer`, and create
/// `save_out` once.
pub fn begin_save_buffer(g: &mut Game) {
    // Java: `if (f1a == null) f1a = new ByteArrayOutputStream(); else f1a.reset();`
    // (Some-first here; behaviorally identical to the null-check.)
    if let Some(b) = g.shell.save_buffer.as_mut() {
        b.reset();
    } else {
        g.shell.save_buffer = Some(ByteSink::new());
    }
    if g.shell.save_out.is_none() {
        g.shell.save_out = Some(());
    }
}

/// `HG.e:(I)V` — `flush_save_buffer`. `toByteArray()` → `write_save_record` when
/// non-empty.
pub fn flush_save_buffer(g: &mut Game, slot: i32) {
    let byte_array = g.shell.save_buffer.as_ref().map(ByteSink::to_byte_array);
    if let Some(byte_array) = byte_array {
        if !byte_array.is_empty() {
            write_save_record(g, slot, &byte_array);
        }
    }
}

/// `HG.h:(I)V` — `begin_load_buffer`. `begin_save_buffer`, read the slot's
/// record, and wrap it in `load_buffer`/`load_in` for deserialization.
pub fn begin_load_buffer(g: &mut Game, slot: i32) {
    begin_save_buffer(g);
    let record = read_save_record(g, slot);
    if let Some(bytes) = record {
        g.shell.load_buffer = Some(ByteSource::new(bytes));
        g.shell.load_in = Some(());
    }
}

// --- RMS record layer ------------------------------------------------------

/// `HG.c:(I)Z` — `save_slot_openable`. `openRecordStore("RECSTR"+slot, false)`;
/// true if it opens (the store exists), false on the not-found exception.
pub fn save_slot_openable(g: &mut Game, slot: i32) -> bool {
    let name = store_name(slot);
    // openRecordStore(name, false): opens (true) or throws not-found (false).
    g.shell.rms.open(&name, false).is_ok()
}

/// `HG.d:(I)V` — `delete_save_slot`. Delete record 1 and the whole store.
pub fn delete_save_slot(g: &mut Game, slot: i32) {
    if save_slot_openable(g, slot) {
        let name = store_name(slot);
        if g.shell.rms.open(&name, false).is_ok() {
            let store = g.shell.rms.get_mut(&name).unwrap();
            if store.num_records() == 1 {
                store.delete_record(1);
            }
            g.shell.rms.delete_store(&name);
        }
    }
}

/// `HG.c:()V` — `persist_context_register` (batch 6): write the
/// settings/context byte block into RMS slot 0, ignoring the status.
pub fn persist_context_register(g: &mut Game) {
    let arr = g.shell.context_register.clone();
    let _ = write_save_record(g, 0, &arr); // b(0, e)
}

/// `HG.q:()V` — `load_context_register` (batch 6): read the settings/context
/// byte block from RMS slot 0. A length mismatch replaces the block with a
/// fresh zeroed one WITHOUT persisting; a missing slot zeroes the live block
/// field by field and persists it.
pub fn load_context_register(g: &mut Game) {
    if save_slot_openable(g, 0) {
        g.shell.context_register =
            read_save_record(g, 0).expect("slot 0 opened: the record reads (Java NPE on null)");
        if g.shell.context_register.len() != 7 {
            g.shell.context_register = vec![0i8; 7];
        }
    } else {
        g.shell.context_register[0] = 0;
        g.shell.context_register[1] = 0;
        g.shell.context_register[2] = 0;
        g.shell.context_register[5] = 0;
        g.shell.context_register[6] = 0;
        g.shell.context_register[3] = 0;
        g.shell.context_register[4] = 0;
        persist_context_register(g); // c()
    }
}

/// `HG.a:(I)[B` — `read_save_record`. Open + `getRecord(1)`; sets `rms_status`
/// 0 (read) / -1 (missing). Returns the bytes or `None`.
pub fn read_save_record(g: &mut Game, slot: i32) -> Option<Vec<i8>> {
    g.shell.rms_status = -1;
    let name = store_name(slot);
    match g.shell.rms.open(&name, false) {
        Ok(_) => match g.shell.rms.get(&name).unwrap().get_record(1) {
            Ok(rec) => {
                g.shell.rms_status = 0;
                Some(rec)
            }
            Err(_) => {
                g.shell.rms_status = -1;
                None
            }
        },
        Err(_) => {
            g.shell.rms_status = -1;
            None
        }
    }
}

/// `HG.a:(I[B)I` — `write_save_record`. Open (create) then `addRecord`/
/// `setRecord`; sets `rms_status` 0 (written) / -2 (out of space). Returns
/// `rms_status`. The `len * 2` free-space check is the method's only arithmetic
/// (numeric shape [imul]); the placeholder `addRecord` + cleanup `delete` on the
/// out-of-space path is preserved.
pub fn write_save_record(g: &mut Game, slot: i32, arr: &[i8]) -> i32 {
    g.shell.rms_status = 0;
    let name = store_name(slot);
    let mut just_added = false;
    let mut opened = false;
    // openRecordStore(name, true) — create if necessary; never NotFound.
    if g.shell.rms.open(&name, true).is_ok() {
        opened = true;
        let store = g.shell.rms.get_mut(&name).unwrap();
        if store.num_records() < 1 {
            store.add_record(arr, 0, 1);
            just_added = true;
        }
        if store.size_available() < (arr.len() as i32).wrapping_mul(2) {
            g.shell.rms_status = -2;
        } else {
            store.set_record(1, arr, 0, arr.len());
            just_added = false;
        }
    }
    if opened && just_added {
        // closeRecordStore succeeded and the placeholder was never overwritten:
        // clean the slot back up.
        delete_save_slot(g, slot);
    }
    g.shell.rms_status
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn int_array_round_trips_through_the_byte_streams() {
        let mut g = Game::default();
        // Serialize two arrays into the save buffer, hand the bytes to the load
        // buffer, and read them back — the exact save<->load primitive path.
        begin_save_buffer(&mut g);
        let a = [1, -2, 3, i32::MIN, i32::MAX, 0];
        let b = [42];
        write_int_array(&mut g, &a);
        write_int_array(&mut g, &b);

        // Move the serialized bytes into the load side (as begin_load_buffer would
        // via a record), bypassing RMS for the primitive-level round trip.
        let bytes = g.shell.save_buffer.as_ref().unwrap().to_byte_array();
        g.shell.load_buffer = Some(ByteSource::new(bytes));

        assert_eq!(read_int_array(&mut g).unwrap(), a.to_vec());
        assert_eq!(read_int_array(&mut g).unwrap(), b.to_vec());
        // Reading past the end raises EOF, never panics.
        assert!(matches!(read_int_array(&mut g), Err(JavaError::Io(_))));
    }

    #[test]
    fn full_save_slot_round_trips_through_rms() {
        let mut g = Game::default();
        let payload = [7, 8, 9, -100000, 100000];

        begin_save_buffer(&mut g);
        write_int_array(&mut g, &payload);
        flush_save_buffer(&mut g, 2);

        assert!(save_slot_openable(&mut g, 2));
        assert!(!save_slot_openable(&mut g, 3)); // never written

        begin_load_buffer(&mut g, 2);
        assert_eq!(g.shell.rms_status, 0);
        assert_eq!(read_int_array(&mut g).unwrap(), payload.to_vec());
    }

    #[test]
    fn delete_removes_a_written_slot() {
        let mut g = Game::default();
        begin_save_buffer(&mut g);
        write_int_array(&mut g, &[1, 2, 3]);
        flush_save_buffer(&mut g, 1);
        assert!(save_slot_openable(&mut g, 1));
        delete_save_slot(&mut g, 1);
        assert!(!save_slot_openable(&mut g, 1));
    }

    #[test]
    fn out_of_space_sets_status_minus_two_and_cleans_up() {
        // Perturbation control (R3): shrink the store so the `len*2` check trips.
        let mut g = Game::default();
        begin_save_buffer(&mut g);
        write_int_array(&mut g, &[1, 2, 3, 4]);
        let bytes = g.shell.save_buffer.as_ref().unwrap().to_byte_array();
        // Pre-create the store with no free space, then write.
        let name = store_name(5);
        g.shell.rms.open(&name, true).unwrap();
        g.shell.rms.get_mut(&name).unwrap().size_available = 0;
        let status = write_save_record(&mut g, 5, &bytes);
        assert_eq!(status, -2);
    }
}
