//! A record's `Module` and store path by record number, across the module and provider split: a module's are in its entry (`ModuleEntry`), a service file's in the provider cells.

use super::module_index::index;
use super::provider_cells::{DKRT_PROVIDERS, PROVIDER_PATHS};
use core::ptr::addr_of_mut;
use dkrt_abi::module::Module;
use dkrt_abi::{PROVIDER_BASE, REC_MAX};

/// What a module record with no entry reads as: unused.
static NO_MODULE: Module = Module {
    used: 0,
    name: [0; 32],
    version: 0,
    base: 0,
    size: 0,
    fini: 0,
};
static NO_PATH: [u8; 64] = [0; 64];

/// Does `owner` (a record index + 1) name a record that holds a loaded file (`used`: 1 loaded, 2 loading)? 0 and an owner past the records name none.
pub unsafe fn is_loaded(owner: u8) -> bool {
    let rec = usize::from(owner);
    rec != 0 && rec <= REC_MAX && module(rec - 1).used != 0
}

/// The record `rec` (below `REC_MAX`): unused when it is a module that has no entry.
pub unsafe fn module(rec: usize) -> &'static Module {
    if rec < PROVIDER_BASE {
        match index().get(rec) {
            Some(r) => &*(r.entry().module() as *const Module),
            None => &NO_MODULE,
        }
    } else {
        &(*addr_of_mut!(DKRT_PROVIDERS))[rec - PROVIDER_BASE]
    }
}

/// The `Module` and the store path of service record `rec` (at or above `PROVIDER_BASE`): the cells to fill when its file is placed.
pub unsafe fn provider_cells(rec: usize) -> (&'static mut Module, &'static mut [u8; 64]) {
    let j = rec - PROVIDER_BASE;
    (
        &mut (*addr_of_mut!(DKRT_PROVIDERS))[j],
        &mut (*addr_of_mut!(PROVIDER_PATHS))[j],
    )
}

/// The record `rec` to write: `None` for a module that has no entry (its entry is written where the record is, before it is published).
pub unsafe fn module_mut(rec: usize) -> Option<&'static mut Module> {
    if rec < PROVIDER_BASE {
        index()
            .get(rec)
            .map(|r| &mut *(r.entry_mut().module_mut() as *mut Module))
    } else {
        Some(&mut (*addr_of_mut!(DKRT_PROVIDERS))[rec - PROVIDER_BASE])
    }
}

/// The runtime version module record `rec` needs (`MODULES` reports it); 0 for a record that has no entry.
pub unsafe fn runtime(rec: usize) -> u32 {
    index().get(rec).map_or(0, |r| r.entry().runtime())
}

/// Was a menu object built for module record `rec` (`dkrt_menu_built`)? A module with one is not unloaded or reloaded.
pub unsafe fn menus_held(rec: usize) -> bool {
    index().get(rec).is_some_and(|r| r.entry().menu_objs() != 0)
}

/// The store path of record `rec` to write: `None` for a module that has no entry.
pub unsafe fn path_mut(rec: usize) -> Option<&'static mut [u8; 64]> {
    if rec < PROVIDER_BASE {
        index()
            .get(rec)
            .map(|r| &mut *(r.entry_mut().path_mut() as *mut [u8; 64]))
    } else {
        Some(&mut (*addr_of_mut!(PROVIDER_PATHS))[rec - PROVIDER_BASE])
    }
}

/// The store path record `rec` was loaded from (NUL padded); empty for a module that has no entry.
pub unsafe fn path(rec: usize) -> &'static [u8; 64] {
    if rec < PROVIDER_BASE {
        match index().get(rec) {
            Some(r) => &*(r.entry().path() as *const [u8; 64]),
            None => &NO_PATH,
        }
    } else {
        &(*addr_of_mut!(PROVIDER_PATHS))[rec - PROVIDER_BASE]
    }
}
