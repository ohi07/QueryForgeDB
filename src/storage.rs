mod snapshot;

use std::collections::BTreeMap;

/// Owned binary keys and values, ordered lexicographically by key.
/// All entries disappear when the store is dropped.
#[derive(Default)]
pub struct MemoryStore {
    entries: BTreeMap<Vec<u8>, Vec<u8>>,
    pub(crate) cache: Option<crate::engine::ReadCache>,
}

impl MemoryStore {
    /// Insert or replace an entry, returning the previous value.
    pub fn put(&mut self, key: &[u8], value: &[u8]) -> Option<Vec<u8>> {
        self.cache = None;
        self.entries.insert(key.to_vec(), value.to_vec())
    }

    pub fn get(&self, key: &[u8]) -> Option<&[u8]> {
        self.entries.get(key).map(Vec::as_slice)
    }

    pub fn delete(&mut self, key: &[u8]) -> Option<Vec<u8>> {
        self.cache = None;
        self.entries.remove(key)
    }

    /// Scan all entries without copying their contents.
    pub fn scan(&self) -> impl Iterator<Item = (&[u8], &[u8])> {
        self.entries
            .iter()
            .map(|(k, v)| (k.as_slice(), v.as_slice()))
    }
}
