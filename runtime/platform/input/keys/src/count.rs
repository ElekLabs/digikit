//! One counter.

use core::cell::Cell;

/// A counter: one 32-bit word that only the capture adds to.
#[repr(transparent)]
pub(crate) struct Count(Cell<u32>);

impl Count {
    pub(crate) const fn new() -> Self {
        Self(Cell::new(0))
    }

    pub(crate) fn bump(&self) {
        self.0.set(self.0.get().wrapping_add(1));
    }

    pub(crate) fn get(&self) -> u32 {
        self.0.get()
    }
}
