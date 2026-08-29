//! Disk persistence for the game's MIDP RMS record stores — a HOST concern.
//!
//! The transliteration models `javax.microedition.rms.RecordStore` as an in-memory
//! namespace ([`gothic_game_xlat::rms::RmsRuntime`], owned by `g.shell.rms`): the
//! campaign save/load (`c.e`/`c.d`), the settings/context register (slot 0), and the
//! two-slot save timestamps all persist INTO that namespace. But it is RAM only — a
//! save vanishes when the process exits. On a real phone the RMS is device-backed
//! and survives a power cycle; this module gives the desktop host the same property
//! by mirroring the RMS to a file and restoring it at construction.
//!
//! **The sim stays pure (no disk I/O inside the transliteration).** The RMS state is
//! read/written entirely here, over `RmsRuntime`'s public fields; the host loads the
//! file into `g.shell.rms` before the boot's settings read (so persisted settings
//! and saves are visible) and writes it back whenever it changes (a menu Save, a
//! map-transition autosave, or the first-boot settings write).
//!
//! The file is keyed by the loaded build's content hash (rulebook R2/R10 — identity
//! is the payload hash, not the filename), so two different JARs never collide.
//!
//! Malformed persisted bytes are REJECTED, never trusted (rulebook R10): a truncated
//! or corrupt file yields `None` and the host boots with a fresh (empty) RMS, exactly
//! as a first launch would — it never panics on bad data.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use gothic_game_xlat::rms::{RecordStore, RmsRuntime};
use sha2::{Digest, Sha256};

/// File magic + a one-byte format version. Bump the trailing byte on any layout
/// change so an old file is rejected (`None`) instead of misread.
const MAGIC: &[u8; 6] = b"G3RMS\x01";

/// The host's per-user data directory: `$XDG_DATA_HOME/gothic-linux` (falling back to
/// `$HOME/.local/share/gothic-linux`). `None` when neither is set (no home) — the
/// host then simply runs without persistence, still fully playable.
pub fn data_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(base.join("gothic-linux"))
}

/// The on-disk RMS file for the build at `jar_path`, under `data_dir`. The name pairs
/// a human-readable stem with the JAR's content hash so different builds never share
/// a file even when their filenames match: `saves/<stem>.<sha256[..16]>.rms`.
pub fn rms_path(data_dir: &Path, jar_path: &Path) -> std::io::Result<PathBuf> {
    let bytes = std::fs::read(jar_path)?;
    let digest = Sha256::digest(&bytes);
    let hash16: String = digest.iter().take(8).map(|b| format!("{b:02x}")).collect();
    let stem = jar_path
        .file_stem()
        .and_then(|s| s.to_str())
        .map(sanitize)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "build".to_string());
    Ok(data_dir.join("saves").join(format!("{stem}.{hash16}.rms")))
}

/// Keep a filename to a safe, boring charset (the human-readable half of the key).
fn sanitize(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Serialize the whole RMS namespace to the on-disk byte format. Deterministic: the
/// stores are emitted in sorted name order so an unchanged RMS serializes identically
/// (letting the host skip no-op writes).
///
/// Layout (all integers little-endian):
/// `MAGIC(6) | store_count u32 | { name_len u32, name, size_available i32,
/// record_count u32, { rec_len u32, rec_bytes } } ...`
pub fn serialize(rms: &RmsRuntime) -> Vec<u8> {
    let mut names: Vec<&String> = rms.stores.keys().collect();
    names.sort();

    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&(names.len() as u32).to_le_bytes());
    for name in names {
        let store = &rms.stores[name];
        out.extend_from_slice(&(name.len() as u32).to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&store.size_available.to_le_bytes());
        out.extend_from_slice(&(store.records.len() as u32).to_le_bytes());
        for rec in &store.records {
            out.extend_from_slice(&(rec.len() as u32).to_le_bytes());
            // i8 records go out as their raw byte pattern.
            out.extend(rec.iter().map(|&b| b as u8));
        }
    }
    out
}

/// Parse the on-disk byte format back into an [`RmsRuntime`]. Returns `None` for any
/// malformed or truncated input (rulebook R10) — a bad magic/version, a length that
/// runs past the buffer, or trailing garbage — so the host can fall back to a fresh
/// RMS instead of trusting corrupt bytes. Never panics.
pub fn deserialize(bytes: &[u8]) -> Option<RmsRuntime> {
    let mut r = Reader::new(bytes);
    if r.take(6)? != MAGIC {
        return None;
    }
    let store_count = r.u32()? as usize;
    // Guard against an absurd count claiming to describe more stores than the buffer
    // could possibly hold (each store costs at least a few bytes).
    if store_count > bytes.len() {
        return None;
    }
    let mut stores: HashMap<String, RecordStore> = HashMap::with_capacity(store_count);
    for _ in 0..store_count {
        let name_len = r.u32()? as usize;
        let name = String::from_utf8(r.take(name_len)?.to_vec()).ok()?;
        let size_available = r.i32()?;
        let record_count = r.u32()? as usize;
        if record_count > bytes.len() {
            return None;
        }
        let mut records: Vec<Vec<i8>> = Vec::with_capacity(record_count);
        for _ in 0..record_count {
            let rec_len = r.u32()? as usize;
            let rec = r.take(rec_len)?.iter().map(|&b| b as i8).collect();
            records.push(rec);
        }
        stores.insert(
            name,
            RecordStore {
                records,
                size_available,
            },
        );
    }
    // Reject trailing bytes: a well-formed file is consumed exactly.
    if !r.at_end() {
        return None;
    }
    Some(RmsRuntime { stores })
}

/// A bounds-checked forward reader — every read either advances within the buffer or
/// returns `None`, so a truncated file can never index out of range.
struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Reader { buf, pos: 0 }
    }
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(n)?;
        let slice = self.buf.get(self.pos..end)?;
        self.pos = end;
        Some(slice)
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn i32(&mut self) -> Option<i32> {
        Some(i32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn at_end(&self) -> bool {
        self.pos == self.buf.len()
    }
}

/// A persistence handle bound to one on-disk file. Holds the last bytes written so a
/// flush that would not change the file is skipped (cheap per-tick change detection).
pub struct Persist {
    path: PathBuf,
    last: Vec<u8>,
}

impl Persist {
    /// Open persistence for `path`, restoring any RMS already on disk. Returns the
    /// handle and the restored runtime (`None` when the file is absent or malformed —
    /// R10; the caller then boots with a fresh RMS). Never fails on a missing file.
    pub fn load(path: PathBuf) -> (Persist, Option<RmsRuntime>) {
        match std::fs::read(&path) {
            Ok(bytes) => {
                let restored = deserialize(&bytes);
                // Remember the exact bytes we read so an unchanged RMS is not rewritten;
                // a corrupt file (restored == None) is left untouched until a real save
                // overwrites it (`last` stays empty so the first good flush writes).
                let last = if restored.is_some() {
                    bytes
                } else {
                    Vec::new()
                };
                (Persist { path, last }, restored)
            }
            Err(_) => (
                Persist {
                    path,
                    last: Vec::new(),
                },
                None,
            ),
        }
    }

    /// Write `rms` to disk if it differs from the last write. Returns `Ok(true)` when
    /// bytes were written, `Ok(false)` when nothing changed. Writes atomically (temp
    /// file + rename) so an interrupted write never leaves a half-written save.
    pub fn flush(&mut self, rms: &RmsRuntime) -> std::io::Result<bool> {
        let bytes = serialize(rms);
        if bytes == self.last {
            return Ok(false);
        }
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = self.path.with_extension("rms.tmp");
        std::fs::write(&tmp, &bytes)?;
        std::fs::rename(&tmp, &self.path)?;
        self.last = bytes;
        Ok(true)
    }

    /// The file this handle persists to.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(records: Vec<Vec<i8>>, size: i32) -> RecordStore {
        RecordStore {
            records,
            size_available: size,
        }
    }

    fn sample() -> RmsRuntime {
        let mut stores = HashMap::new();
        stores.insert("RECSTR0".to_string(), store(vec![vec![0i8; 7]], 1 << 20));
        stores.insert(
            "RECSTR2".to_string(),
            store(vec![vec![-1i8, 2, -3, 127, -128]], 1234),
        );
        // A store with no records (a created-but-empty slot).
        stores.insert("RECSTR9".to_string(), store(vec![], 42));
        RmsRuntime { stores }
    }

    #[test]
    fn round_trips_every_store_record_and_size() {
        let rms = sample();
        let back = deserialize(&serialize(&rms)).expect("round trip");
        assert_eq!(back.stores.len(), rms.stores.len());
        for (name, s) in &rms.stores {
            let b = back.stores.get(name).expect("store present");
            assert_eq!(b.records, s.records, "records for {name}");
            assert_eq!(b.size_available, s.size_available, "size for {name}");
        }
    }

    #[test]
    fn serialize_is_deterministic_regardless_of_map_order() {
        // Two RMS built by inserting the same stores in different orders serialize
        // identically (sorted names), so the per-tick "changed?" check is stable.
        let a = sample();
        let mut b_stores = HashMap::new();
        b_stores.insert("RECSTR9".to_string(), store(vec![], 42));
        b_stores.insert(
            "RECSTR2".to_string(),
            store(vec![vec![-1i8, 2, -3, 127, -128]], 1234),
        );
        b_stores.insert("RECSTR0".to_string(), store(vec![vec![0i8; 7]], 1 << 20));
        let b = RmsRuntime { stores: b_stores };
        assert_eq!(serialize(&a), serialize(&b));
    }

    #[test]
    fn malformed_input_is_rejected_without_panicking() {
        // Empty, bad magic, wrong version, truncated body, and trailing garbage all
        // return None (R10) — never a panic.
        assert!(deserialize(&[]).is_none(), "empty");
        assert!(deserialize(b"NOPES\x01").is_none(), "bad magic");
        assert!(deserialize(b"G3RMS\x00").is_none(), "wrong version");

        let good = serialize(&sample());
        for cut in 0..good.len() {
            // Every truncation is rejected cleanly (no panic, no partial trust).
            assert!(deserialize(&good[..cut]).is_none(), "truncated at {cut}");
        }
        let mut trailing = good.clone();
        trailing.push(0xAB);
        assert!(deserialize(&trailing).is_none(), "trailing garbage");

        // A wildly large store count must not attempt a huge allocation.
        let mut huge = MAGIC.to_vec();
        huge.extend_from_slice(&u32::MAX.to_le_bytes());
        assert!(deserialize(&huge).is_none(), "absurd store count");
    }

    #[test]
    fn flush_writes_once_then_skips_unchanged() {
        let dir = std::env::temp_dir().join(format!("g3persist-{}", std::process::id()));
        let path = dir.join("test.rms");
        let _ = std::fs::remove_dir_all(&dir);

        let (mut p, restored) = Persist::load(path.clone());
        assert!(restored.is_none(), "no file yet");

        let rms = sample();
        assert!(p.flush(&rms).expect("write"), "first flush writes");
        assert!(!p.flush(&rms).expect("noop"), "unchanged flush is skipped");

        // A fresh handle restores exactly what was written.
        let (_p2, restored2) = Persist::load(path.clone());
        let restored2 = restored2.expect("restored");
        assert_eq!(serialize(&restored2), serialize(&rms));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
