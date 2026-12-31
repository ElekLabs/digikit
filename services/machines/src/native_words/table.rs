//! `NativeWords`, the owner of the table the hooks of the frame builder's interrupt read: for each run-time machine type, the parameter codes on the two words. A type
//! with a code there keeps its two words as they are; every other type has them split from its sample number, as stock does.
use crate::registry::MAX_MACH;
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// How many words there are: a table entry holds one code for each.
pub const WORDS: usize = 2;

/// The table the hooks read (`hooks-dt2.s` knows this layout): the type of the first entry, the number of entries (0 while no type has a code: the gates then ask
/// nothing), the first of the two words (`native_words` of the
/// device file), then one entry for each type from the first: the code on that word in the high half, the code on the word after it in the low half, 0 for none.
#[repr(C)]
pub struct NativeTable {
    first: AtomicU32,
    count: AtomicU32,
    word: AtomicU32,
    codes: [AtomicU32; MAX_MACH],
}

impl NativeTable {
    pub const fn new() -> NativeTable {
        NativeTable {
            first: AtomicU32::new(0),
            count: AtomicU32::new(0),
            word: AtomicU32::new(0),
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

    /// Run-time type `k`, from the first one (`first`), has the parameter codes `codes`: on `word` and on the word after it, 0 for none. A type with none leaves the words
    /// to the sample number.
    pub fn take(&self, first: u32, k: usize, word: u32, codes: [u32; WORDS]) {
        self.0.first.store(first, Relaxed);
        self.0.word.store(word, Relaxed);
        if let Some(of_type) = self.0.codes.get(k) {
            of_type.store(codes[0] << 16 | codes[1] & 0xffff, Relaxed);
        }
        self.publish();
    }

    /// Type `k` is no machine of a module any more.
    pub fn give_back(&self, k: usize) {
        if let Some(of_type) = self.0.codes.get(k) {
            of_type.store(0, Relaxed);
        }
        self.publish();
    }

    /// The number of entries, stored after the codes.
    fn publish(&self) {
        let any = self.0.codes.iter().any(|c| c.load(Relaxed) != 0);
        let count = if any { MAX_MACH as u32 } else { 0 };
        self.0.count.store(count, Relaxed);
    }
}

#[cfg(test)]
mod tests;
