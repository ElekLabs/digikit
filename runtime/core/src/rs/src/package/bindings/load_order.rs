//! `LoadOrder`: the records of the live modules, the first loaded first. A record number says nothing about age: a module loaded live goes into the first free record, which may be a low
//! one. All zero is empty.

use dkrt_abi::PROVIDER_BASE;

pub(super) struct LoadOrder {
    records: [u8; PROVIDER_BASE],
    len: u8,
}

// a record number is kept in a byte
const _: () = assert!(PROVIDER_BASE <= u8::MAX as usize);

impl LoadOrder {
    pub(super) const fn new() -> LoadOrder {
        LoadOrder {
            records: [0; PROVIDER_BASE],
            len: 0,
        }
    }

    /// Put record `rec` at the end. A record that has a place keeps it.
    pub(super) fn append(&mut self, rec: usize) -> bool {
        if self.records().contains(&(rec as u8)) {
            return false;
        }
        // there is a place for each record
        let Some(last) = self.records.get_mut(usize::from(self.len)) else {
            return false;
        };
        *last = rec as u8;
        self.len += 1;
        true
    }

    /// Take record `rec` out; the ones after it move up. `false` when it had no place.
    pub(super) fn remove(&mut self, rec: usize) -> bool {
        let mut kept = 0;
        for i in 0..usize::from(self.len) {
            let Some(&r) = self.records.get(i) else { break };
            if usize::from(r) == rec {
                continue;
            }
            if let Some(slot) = self.records.get_mut(kept) {
                *slot = r;
                kept += 1;
            }
        }
        let found = kept < usize::from(self.len);
        self.len = kept as u8;
        found
    }

    /// The records that have a place, the first first.
    pub(super) fn records(&self) -> &[u8] {
        self.records.get(..usize::from(self.len)).unwrap_or(&[])
    }
}
