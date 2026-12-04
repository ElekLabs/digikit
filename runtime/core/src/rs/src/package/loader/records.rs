//! The loader's records: one per loaded file, `REC_MAX` of them. Records below `PROVIDER_BASE` are the module records of `DKRT_STATE.modules` (their layout and
//! the tables the proof tools read stay as they are); the records after them are the provider files' (R12-3), kept in `DKRT_PROVIDERS`, a symbol of the patch plan beside `DKRT_STATE`, so host tools read them with the same layout.
//! Only the loader writes them. Provider records have no menu and no runtime-version cell: those tables stay `PROVIDER_BASE` long.

use crate::package::resident::state::st;
use crate::package::resident::state::{menu_objs, menus, module_runtime, paths};
use core::ptr::addr_of_mut;
use dkrt_abi::module::Module;
pub use dkrt_abi::REC_MAX;
use dkrt_abi::{PROVIDER_BASE, REC_CEIL};
use dkrt_sdk::PROVIDER_MAX;

/// The provider records, `Module` records like `DKRT_STATE.modules` (record `PROVIDER_BASE + j` is slot `j`); the load-table decoder reads them.
#[no_mangle]
pub static mut DKRT_PROVIDERS: [Module; PROVIDER_MAX] = unsafe { core::mem::zeroed() };
static mut PROVIDER_PATHS: [[u8; 64]; PROVIDER_MAX] = [[0; 64]; PROVIDER_MAX];
/// The content hash of the file each provider record was loaded from (`Staged::hash`): what the MODULES reply says a running service is, whatever the card holds now.
static mut PROVIDER_HASHES: [u32; PROVIDER_MAX] = [0; PROVIDER_MAX];

/// Is record `rec` a service (a provider record)? The records below `PROVIDER_BASE` are the modules of the selection, the rest are the services the search found: the one
/// place that says where the split is.
pub const fn is_service_rec(rec: usize) -> bool {
    rec >= PROVIDER_BASE
}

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

/// Keep the content hash of the file record `rec` was loaded from; a module record has no cell (its file is not asked about).
pub unsafe fn set_hash(rec: usize, hash: u32) {
    if is_service_rec(rec) {
        (*addr_of_mut!(PROVIDER_HASHES))[rec - PROVIDER_BASE] = hash;
    }
}

/// The content hash of the file service record `rec` was loaded from; 0 for a module record.
pub unsafe fn hash(rec: usize) -> u32 {
    if is_service_rec(rec) {
        (*addr_of_mut!(PROVIDER_HASHES))[rec - PROVIDER_BASE]
    } else {
        0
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

/// Test only: every provider record unused.
#[cfg(test)]
pub unsafe fn reset() {
    *addr_of_mut!(DKRT_PROVIDERS) = core::mem::zeroed();
    *addr_of_mut!(PROVIDER_PATHS) = [[0; 64]; PROVIDER_MAX];
    *addr_of_mut!(PROVIDER_HASHES) = [0; PROVIDER_MAX];
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{DKRT_MENUS, DKRT_MENU_OBJS, DKRT_PATHS};
    use crate::test_lock::LOCK;

    #[test]
    fn module_and_provider_records_are_apart_and_the_state_layout_holds() {
        let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
        unsafe {
            assert_eq!(REC_MAX, REC_CEIL + PROVIDER_MAX);
            module(REC_CEIL - 1).base = 1;
            module(PROVIDER_BASE).base = 2;
            module(REC_MAX - 1).base = 3;
            assert_eq!(
                (
                    st().modules[REC_CEIL - 1].base,
                    module(PROVIDER_BASE).base,
                    module(REC_MAX - 1).base
                ),
                (1, 2, 3)
            );
            path(0)[0] = b'm';
            path(PROVIDER_BASE)[0] = b'p';
            assert_eq!(
                (
                    DKRT_PATHS[0][0],
                    path(PROVIDER_BASE)[0],
                    path(REC_MAX - 1)[0]
                ),
                (b'm', b'p', 0)
            );
            // a provider has no menu or runtime cell: the call is a no-op
            set_menu(PROVIDER_BASE, 7);
            set_runtime(REC_MAX - 1, 7);
            DKRT_MENU_OBJS[0] = 3;
            set_menu(0, 9);
            assert_eq!(DKRT_MENUS[0], 9);
            assert_eq!(
                DKRT_MENU_OBJS[0], 0,
                "a module that loads into the record starts with no menu objects"
            );
            *st() = core::mem::zeroed();
            *addr_of_mut!(DKRT_PROVIDERS) = core::mem::zeroed();
            *addr_of_mut!(PROVIDER_PATHS) = [[0; 64]; PROVIDER_MAX];
            DKRT_PATHS[0][0] = 0;
            DKRT_MENUS[0] = 0;
        }
    }
}
