//! `NativeWords`, the owner of the table the hooks of the frame builder's interrupt read: for each run-time machine type, the parameter codes on the two words. A type
//! with a code there keeps its two words as they are; every other type has them split from its sample number, as stock does.
use crate::registry::MAX_MACH;
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// The first of the two words; the assembler hooks name both.
pub const FIRST_WORD: u8 = 29;
/// How many words there are.
pub const WORDS: usize = 2;

/// The table the hooks read (`hooks-dt2.s` knows this layout): the type of the first entry, the number of entries, then one entry for each type from the first: the
/// code on `FIRST_WORD` in the high half, the code on the word after it in the low half, 0 for none.
#[repr(C)]
pub struct NativeTable {
    first: AtomicU32,
    count: u32,
    codes: [AtomicU32; MAX_MACH],
}

impl NativeTable {
    pub const fn new() -> NativeTable {
        NativeTable {
            first: AtomicU32::new(0),
            count: MAX_MACH as u32,
            codes: [const { AtomicU32::new(0) }; MAX_MACH],
        }
    }
}

impl Default for NativeTable {
    fn default() -> NativeTable {
        NativeTable::new()
    }
}

/// The table the hooks read by name. Each word is aligned, written by the task that fills and frees machine rows.
#[no_mangle]
pub static DKRT_NATIVE_WORDS: NativeTable = NativeTable::new();

/// The owner of a table.
pub struct NativeWords<'a>(&'a NativeTable);

impl NativeWords<'static> {
    /// The owner of the table of the device.
    pub const fn bound() -> Self {
        NativeWords(&DKRT_NATIVE_WORDS)
    }
}

impl<'a> NativeWords<'a> {
    pub const fn over(table: &'a NativeTable) -> Self {
        NativeWords(table)
    }

    /// Run-time type `k`, from the first one (`first`), has the parameters `codes`, each with its word. A type with none leaves the words to the sample number.
    pub fn take(&self, first: u32, k: usize, codes: impl Iterator<Item = (u8, u32)>) {
        self.0.first.store(first, Relaxed);
        self.put(k, codes);
    }

    /// Type `k` is no machine of a module any more.
    pub fn give_back(&self, k: usize) {
        self.put(k, core::iter::empty());
    }

    fn put(&self, k: usize, codes: impl Iterator<Item = (u8, u32)>) {
        let entry = codes.fold(0, |entry, (word, code)| {
            let shift = if word == FIRST_WORD { 16 } else { 0 };
            entry | (code & 0xffff) << shift
        });
        if let Some(of_type) = self.0.codes.get(k) {
            of_type.store(entry, Relaxed);
        }
    }
}

#[cfg(test)]
mod tests;
