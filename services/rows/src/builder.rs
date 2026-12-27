//! What the collections of the machines and fx services share (docs/plans/sdk.md 6.3): the first error kept, the length of a text field, and the gate that says which module
//! record the collection is open for. Each service owns its collection and its gate; this crate owns the rules.
use core::ptr::{read_volatile, write_volatile};
use dkrt_sdk::{E_FORMAT, OK};

/// The status of a read of a declaration entry (`CoreApi::declared_*`): one the core could not give, as the module damaged it since its load, is `E_FORMAT`.
#[inline(always)]
pub fn given(status: i32) -> Result<(), i32> {
    if status == OK {
        Ok(())
    } else {
        Err(E_FORMAT)
    }
}

/// The length of the NUL-terminated text in a field.
pub fn len_of(s: &[u8]) -> usize {
    let mut n = 0;
    while n < s.len() && s[n] != 0 {
        n += 1;
    }
    n
}

/// Keep the first error.
pub fn fail(err: &mut i32, e: i32) {
    if *err == 0 {
        *err = e;
    }
}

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
