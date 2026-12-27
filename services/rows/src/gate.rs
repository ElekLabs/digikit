//! `Gate`: which module record a collection is open for (docs/plans/sdk.md 6.3). The machines and fx services each own one beside their collection.
use core::ptr::{read_volatile, write_volatile};

/// Which module record a collection is open for. A service has one for its collection: `begin` at `Records::begin`, `end` when its commit is over or the module is removed.
pub struct Gate {
    open: u32,
}

impl Gate {
    pub const fn new() -> Gate {
        Gate { open: u32::MAX }
    }
    /// The collection of module record `rec` is open.
    pub fn begin(&mut self, rec: usize) {
        unsafe { write_volatile(&mut self.open, rec as u32) }
    }
    /// Close the gate.
    pub fn end(&mut self) {
        unsafe { write_volatile(&mut self.open, u32::MAX) }
    }
    /// The record the collection is open for (None: none).
    pub fn rec(&self) -> Option<usize> {
        match unsafe { read_volatile(&self.open) } {
            u32::MAX => None,
            r => Some(r as usize),
        }
    }
    /// Is the collection of module record `rec` open?
    pub fn is_open_for(&self, rec: usize) -> bool {
        self.rec() == Some(rec)
    }
}
