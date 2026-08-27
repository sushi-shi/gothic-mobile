//! `javax.microedition.rms.RecordStore` — a minimal in-memory model of the MIDP
//! record store the save system persists into. The device runtime (`gothic-me`)
//! does not model RMS yet; this stand-in lets the save/load methods be
//! transliterated faithfully AND round-tripped (write a slot, read it back).
//!
//! Implementation #1 support. Only the surface the game touches is modeled:
//! `openRecordStore(name, create)`, `getRecord(1)`, `addRecord`, `setRecord(1)`,
//! `getNumRecords`, `getSizeAvailable`, `deleteRecord(1)`, `deleteRecordStore`.
//! Records are 1-indexed as in MIDP; the game only ever uses record 1.

use gothic_jvm::JavaError;
use std::collections::HashMap;

fn not_found(name: &str) -> JavaError {
    JavaError::RecordStore(format!("RecordStoreNotFoundException: {name}"))
}

/// One record store: an ordered list of records (record id = index + 1).
#[derive(Debug, Clone)]
pub struct RecordStore {
    pub records: Vec<Vec<i8>>,
    /// Bytes the store reports free. Large by default so a normal save does not
    /// hit the out-of-space (`rms_status == -2`) branch; a test may shrink it.
    pub size_available: i32,
}

impl Default for RecordStore {
    fn default() -> Self {
        Self {
            records: Vec::new(),
            size_available: 1 << 20,
        }
    }
}

impl RecordStore {
    /// `getNumRecords()`.
    pub fn num_records(&self) -> i32 {
        self.records.len() as i32
    }

    /// `getSizeAvailable()`.
    pub fn size_available(&self) -> i32 {
        self.size_available
    }

    /// `getRecord(id)` (1-indexed); missing id throws.
    pub fn get_record(&self, id: i32) -> Result<Vec<i8>, JavaError> {
        let i = (id - 1) as usize;
        self.records
            .get(i)
            .cloned()
            .ok_or_else(|| JavaError::RecordStore("InvalidRecordIDException".to_string()))
    }

    /// `addRecord(data, offset, numBytes)` — appends; returns the new record id.
    pub fn add_record(&mut self, data: &[i8], offset: usize, num_bytes: usize) -> i32 {
        self.records.push(data[offset..offset + num_bytes].to_vec());
        self.records.len() as i32
    }

    /// `setRecord(id, data, offset, numBytes)` (1-indexed).
    pub fn set_record(&mut self, id: i32, data: &[i8], offset: usize, num_bytes: usize) {
        let i = (id - 1) as usize;
        let rec = data[offset..offset + num_bytes].to_vec();
        if i < self.records.len() {
            self.records[i] = rec;
        } else {
            // Grow to reach the id, as MIDP would not, but never used by the game.
            while self.records.len() <= i {
                self.records.push(Vec::new());
            }
            self.records[i] = rec;
        }
    }

    /// `deleteRecord(id)` (1-indexed).
    pub fn delete_record(&mut self, id: i32) {
        let i = (id - 1) as usize;
        if i < self.records.len() {
            self.records.remove(i);
        }
    }
}

/// The set of named record stores on the device (the RMS namespace).
#[derive(Debug, Default, Clone)]
pub struct RmsRuntime {
    pub stores: HashMap<String, RecordStore>,
}

impl RmsRuntime {
    /// `RecordStore.openRecordStore(name, createIfNecessary)`. Returns a handle
    /// (the name) or, when the store is absent and `create` is false, throws
    /// `RecordStoreNotFoundException`.
    pub fn open(&mut self, name: &str, create: bool) -> Result<String, JavaError> {
        if !self.stores.contains_key(name) {
            if create {
                self.stores.insert(name.to_string(), RecordStore::default());
            } else {
                return Err(not_found(name));
            }
        }
        Ok(name.to_string())
    }

    /// `RecordStore.deleteRecordStore(name)`.
    pub fn delete_store(&mut self, name: &str) {
        self.stores.remove(name);
    }

    pub fn get(&self, name: &str) -> Option<&RecordStore> {
        self.stores.get(name)
    }

    pub fn get_mut(&mut self, name: &str) -> Option<&mut RecordStore> {
        self.stores.get_mut(name)
    }
}
