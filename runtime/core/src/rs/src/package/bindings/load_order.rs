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
        if self.records().any(|r| r == rec) {
            return false;
        }
        self.records[usize::from(self.len)] = rec as u8;
        self.len += 1;
        true
    }

    /// Take record `rec` out; the ones after it move up. `false` when it had no place.
    pub(super) fn remove(&mut self, rec: usize) -> bool {
        let Some(at) = self.records().position(|r| r == rec) else {
            return false;
        };
        self.records.copy_within(at + 1..usize::from(self.len), at);
        self.len -= 1;
        true
    }

    pub(super) fn records(&self) -> impl Iterator<Item = usize> + '_ {
        self.records[..usize::from(self.len)]
            .iter()
            .map(|&r| usize::from(r))
    }
}
