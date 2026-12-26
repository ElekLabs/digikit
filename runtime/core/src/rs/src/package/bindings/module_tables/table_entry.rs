//! `TableEntry`: one entry of a table and the reads of its fields. An entry starts with its own size, and a later SDK appends fields, so a field that an entry of an older, shorter
//! layout does not have reads as 0.

use super::ModuleMemory;

pub(in crate::package::bindings) struct TableEntry {
    at: u32,
    size: u32,
}

impl TableEntry {
    pub(super) fn new(at: u32, size: u32) -> TableEntry {
        TableEntry { at, size }
    }

    /// The word at `field`. `None`: it cannot be read.
    pub(in crate::package::bindings) fn word(
        &self,
        memory: &ModuleMemory,
        field: u32,
    ) -> Option<u32> {
        if !self.has(field) {
            return Some(0);
        }
        memory.word(self.at + field)
    }

    /// The pointer at `field`. `None`: it cannot be read.
    pub(in crate::package::bindings) fn pointer(
        &self,
        memory: &ModuleMemory,
        field: u32,
    ) -> Option<u32> {
        if !self.has(field) {
            return Some(0);
        }
        memory.pointer(self.at + field)
    }

    /// Does an entry of this size have the word at `field`?
    fn has(&self, field: u32) -> bool {
        self.size >= field + 4
    }
}
