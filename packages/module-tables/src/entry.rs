//! [`Entry`]: one declaration of a module and the reads of its fields. It starts with its own size, and a later SDK appends fields, so a field that an entry of an older, shorter layout
//! does not have reads as 0 or null. A field is its byte offset in the entry.

use crate::{Fault, Memory};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Entry {
    at: u32,
    size: u32,
}

impl Entry {
    /// An entry at `at` whose size was read and judged before.
    pub(crate) fn sized(at: u32, size: u32) -> Entry {
        Entry { at, size }
    }

    /// The entry at `at`, of the size its first word gives. The size is not judged.
    pub fn read<M: Memory>(memory: &M, at: u32) -> Result<Entry, Fault> {
        Ok(Entry::sized(at, memory.plain(at)?))
    }

    pub fn at(&self) -> u32 {
        self.at
    }

    pub fn size(&self) -> u32 {
        self.size
    }

    /// Does an entry of this size have the word at `field`?
    pub fn has(&self, field: u32) -> bool {
        self.size >= field + 4
    }

    /// The word at `field`; 0 when the entry has no such field.
    #[inline(never)]
    pub fn word<M: Memory>(&self, memory: &M, field: u32) -> Result<u32, Fault> {
        if !self.has(field) {
            return Ok(0);
        }
        memory.word(self.at + field)
    }

    /// The word at `field` as a number (no pointer); 0 when the entry has no such field.
    #[inline(never)]
    pub fn plain<M: Memory>(&self, memory: &M, field: u32) -> Result<u32, Fault> {
        if !self.has(field) {
            return Ok(0);
        }
        memory.plain(self.at + field)
    }

    /// The pointer at `field`; `None` when it is null or the entry has no such field.
    #[inline(never)]
    pub fn pointer<M: Memory>(&self, memory: &M, field: u32) -> Result<Option<u32>, Fault> {
        if !self.has(field) {
            return Ok(None);
        }
        memory.pointer(self.at + field)
    }

    /// A word of the author's own at `field`, a number or a pointer; `None` when it is 0 or the entry has no such field.
    pub fn value<M: Memory>(&self, memory: &M, field: u32) -> Result<Option<u32>, Fault> {
        match self.pointer(memory, field) {
            Err(Fault::Bare(number)) => Ok(Some(number)),
            value => value,
        }
    }

    /// The address of the function at `field`, checked; `None` when there is none.
    #[inline(never)]
    pub fn code<M: Memory>(&self, memory: &M, field: u32) -> Result<Option<u32>, Fault> {
        match self.pointer(memory, field)? {
            Some(at) if !memory.is_code(at) => Err(Fault::NotCode(at)),
            code => Ok(code),
        }
    }

    /// The text the pointer at `field` points at, of at most `max` bytes; `None` when the pointer is null.
    #[inline(never)]
    pub fn text<'m, M: Memory>(
        &self,
        memory: &'m M,
        field: u32,
        max: usize,
    ) -> Result<Option<&'m [u8]>, Fault> {
        self.pointer(memory, field)?
            .map(|at| memory.text(at, max))
            .transpose()
    }
}

#[cfg(test)]
mod tests;
