//! `ModuleEntries`: the resident core's reads of the modules' entries (`ModuleEntry`). The entries are in the module blocks of the system package's arena; `DKRT_INDEX` holds
//! the address of each, and the package writes it. A slot is read only after the address is checked to be inside the arena and the entry to hold its magic, so a slot that a
//! fault left stale is no entry and never a wild read.

use crate::state::DKRT_INDEX;
use core::ptr::{addr_of, read_volatile};
use dkrt_abi::module::{Module, ModuleEntry};
use dkrt_abi::REC_CEIL;

/// The reads, as functions of the record number; the index is the one static.
pub(crate) struct ModuleEntries;

impl ModuleEntries {
    /// The entry of module record `rec`: `None` when the number is past the table, the slot is empty, the address is not an entry's place in the arena or the magic is gone.
    pub(crate) unsafe fn get(rec: usize) -> Option<&'static mut ModuleEntry> {
        if rec >= REC_CEIL {
            return None;
        }
        let at = read_volatile(addr_of!(DKRT_INDEX[rec]));
        if !Self::in_arena(at) {
            return None;
        }
        let entry = &mut *at;
        entry.is_live().then_some(entry)
    }

    /// The module of record `rec` while it is loaded (`used`), else `None`.
    pub(crate) unsafe fn loaded(rec: usize) -> Option<&'static Module> {
        Self::get(rec)
            .map(|e| &*(e.module() as *const Module))
            .filter(|m| m.used != 0)
    }

    /// The module of record `rec` whether it is loaded or not: a module that was just unloaded or demoted keeps its entry and its name, which is what a fault record names
    /// (`fault::write_hang`). `None` only when there is no entry.
    pub(crate) unsafe fn named(rec: usize) -> Option<&'static Module> {
        Self::get(rec).map(|e| &*(e.module() as *const Module))
    }

    /// Was a menu object built for module record `rec` (`dkrt_menu_built`)?
    pub(crate) unsafe fn menus_held(rec: usize) -> bool {
        Self::get(rec).is_some_and(|e| e.menu_objs() != 0)
    }

    /// Is `at` where an entry may be: inside the arena, aligned, whole? On the host a pointer is no device address; `ModuleEntry::fits` is the rule and is tested over plain
    /// numbers (`module/entry/tests.rs`).
    #[cfg(target_pointer_width = "32")]
    fn in_arena(at: *mut ModuleEntry) -> bool {
        let (lo, hi) = crate::arena::bounds();
        ModuleEntry::fits(at as u32, lo, hi)
    }

    #[cfg(not(target_pointer_width = "32"))]
    fn in_arena(at: *mut ModuleEntry) -> bool {
        !at.is_null()
    }
}

#[cfg(test)]
pub(crate) mod tests;
