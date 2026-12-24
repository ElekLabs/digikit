//! `TableEntry`: one entry of a table and the reads of its fields. An entry starts with its own size, and a later SDK appends fields, so a field that an entry of an older, shorter
//! layout does not have reads as 0.

use super::{ModuleMemory, TableReason, TableRefusal};

pub(in crate::package::bindings) struct TableEntry {
    table: u32,
    index: u32,
    at: u32,
    size: u32,
}

impl TableEntry {
    pub(super) fn new(table: u32, index: u32, at: u32, size: u32) -> TableEntry {
        TableEntry {
            table,
            index,
            at,
            size,
        }
    }

    /// The address of the entry.
    pub(in crate::package::bindings) fn at(&self) -> u32 {
        self.at
    }

    /// The word at `field`.
    pub(in crate::package::bindings) fn word(
        &self,
        memory: &ModuleMemory,
        field: u32,
    ) -> Result<u32, TableRefusal> {
        self.field(field, |at| memory.word(at))
    }

    /// The pointer at `field`.
    pub(in crate::package::bindings) fn pointer(
        &self,
        memory: &ModuleMemory,
        field: u32,
    ) -> Result<u32, TableRefusal> {
        self.field(field, |at| memory.pointer(at))
    }

    fn field(
        &self,
        field: u32,
        read: impl FnOnce(u32) -> Option<u32>,
    ) -> Result<u32, TableRefusal> {
        if self.size >= field + 4 {
            read(self.at + field).ok_or(TableRefusal::of(
                self.table,
                Some(self.index),
                TableReason::OutsideImage,
            ))
        } else {
            Ok(0)
        }
    }
}
