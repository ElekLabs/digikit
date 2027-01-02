//! `ChoiceWords`, the owner of the table that the smoother's hook reads: for each run-time machine type, the words of its sound that are choices.
use crate::choices::MirrorRows;
use crate::registry::MAX_MACH;
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering::Relaxed};

mod copy;

/// The table behind `ChoiceWords`: the layout of the device, the type of the first entry, and one bit for each word of each type (words 0 to 63). The layout is null
/// while no type has a choice, so the interrupt returns at once.
pub struct ChoiceTable {
    rows: AtomicPtr<MirrorRows>,
    first: AtomicU32,
    words: [[AtomicU32; 2]; MAX_MACH],
}

impl ChoiceTable {
    pub const fn new() -> ChoiceTable {
        ChoiceTable {
            rows: AtomicPtr::new(core::ptr::null_mut()),
            first: AtomicU32::new(0),
            words: [const { [const { AtomicU32::new(0) }; 2] }; MAX_MACH],
        }
    }
}

impl Default for ChoiceTable {
    fn default() -> ChoiceTable {
        ChoiceTable::new()
    }
}

/// The table of the device. Each word is aligned, written by the task that fills and frees machine rows.
pub static DKRT_CHOICE_WORDS: ChoiceTable = ChoiceTable::new();

/// The owner of a table.
pub struct ChoiceWords<'a>(&'a ChoiceTable);

impl ChoiceWords<'static> {
    /// The owner of the table of the device.
    pub const fn bound() -> Self {
        ChoiceWords(&DKRT_CHOICE_WORDS)
    }
}

impl<'a> ChoiceWords<'a> {
    pub const fn over(table: &'a ChoiceTable) -> Self {
        ChoiceWords(table)
    }

    /// Run-time type `k`, from the first one (`first`), has its choices on `words` (indices into the sound, below 64). `rows` is the layout of the device; without one
    /// nothing is copied.
    pub fn take(&self, rows: Option<&'static MirrorRows>, first: u32, k: usize, words: &[u8]) {
        let Some(rows) = rows else { return };
        self.0.first.store(first, Relaxed);
        let mut bits = [0u32; 2];
        for &word in words {
            if let Some(half) = bits.get_mut(usize::from(word / 32)) {
                *half |= 1 << (word % 32);
            }
        }
        self.set(k, bits);
        self.publish(rows);
    }

    /// Type `k` is no machine of a module any more.
    pub fn give_back(&self, k: usize) {
        self.set(k, [0, 0]);
        // SAFETY: `publish` stores a pointer to a static or nothing
        if let Some(rows) = unsafe { self.0.rows.load(Relaxed).as_ref() } {
            self.publish(rows);
        }
    }

    /// The choices of type `k`: bit `w % 32` of entry `w / 32` for word `w`; none while the interrupt has nothing to do.
    pub fn of_type(&self, k: usize) -> [u32; 2] {
        match self.0.words.get(k) {
            Some(of_type) if !self.0.rows.load(Relaxed).is_null() => {
                [of_type[0].load(Relaxed), of_type[1].load(Relaxed)]
            }
            _ => [0, 0],
        }
    }

    fn set(&self, k: usize, bits: [u32; 2]) {
        if let Some(of_type) = self.0.words.get(k) {
            of_type[0].store(bits[0], Relaxed);
            of_type[1].store(bits[1], Relaxed);
        }
    }

    /// The layout, stored after the words, while any type has a choice.
    fn publish(&self, rows: &'static MirrorRows) {
        let any = self
            .0
            .words
            .iter()
            .flatten()
            .any(|half| half.load(Relaxed) != 0);
        let rows = if any {
            core::ptr::from_ref(rows).cast_mut()
        } else {
            core::ptr::null_mut()
        };
        self.0.rows.store(rows, Relaxed);
    }
}

#[cfg(test)]
mod tests;
