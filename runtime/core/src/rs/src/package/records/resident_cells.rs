//! The module records and the resident tables beside them (`DKRT_STATE.modules`, `DKRT_PATHS`, `DKRT_MENUS`, `DKRT_MODULE_RUNTIME`), reached by record number across the
//! module and provider split.

use super::provider_cells::{DKRT_PROVIDERS, PROVIDER_PATHS};
use crate::package::resident::state::st;
use crate::package::resident::state::{menu_objs, menus, module_runtime, paths};
use core::ptr::addr_of_mut;
use dkrt_abi::module::Module;
use dkrt_abi::PROVIDER_BASE;

/// The record `rec` (below `REC_MAX`).
pub unsafe fn module(rec: usize) -> &'static mut Module {
    if rec < PROVIDER_BASE {
        &mut st().modules[rec]
    } else {
        &mut (*addr_of_mut!(DKRT_PROVIDERS))[rec - PROVIDER_BASE]
    }
}

/// The store path record `rec` was loaded from (NUL padded).
pub unsafe fn path(rec: usize) -> &'static mut [u8; 64] {
    if rec < PROVIDER_BASE {
        &mut (*paths())[rec]
    } else {
        &mut (*addr_of_mut!(PROVIDER_PATHS))[rec - PROVIDER_BASE]
    }
}

/// The runtime version record `rec` needs (`MODULES` reports it); a provider has no cell.
pub unsafe fn set_runtime(rec: usize, v: u32) {
    if rec < PROVIDER_BASE {
        (*module_runtime())[rec] = v;
    }
}

/// The address of record `rec`'s `menu` (0: none); a provider has none. The record's menu objects (`dkrt_menu_built`) start at 0 with the module in it.
pub unsafe fn set_menu(rec: usize, addr: u32) {
    if rec < PROVIDER_BASE {
        (*menus())[rec] = addr;
        (*menu_objs())[rec] = 0;
    }
}

#[cfg(test)]
mod tests;
