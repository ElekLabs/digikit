//! The provider records and the cells beside them: the `Module` records of the loaded service files, their store paths and content hashes.

use core::ptr::addr_of_mut;
use dkrt_abi::module::Module;
use dkrt_abi::PROVIDER_BASE;
use dkrt_sdk::PROVIDER_MAX;

/// The provider records, `Module` records like `DKRT_STATE.modules` (record `PROVIDER_BASE + j` is slot `j`); the load-table decoder reads them.
#[no_mangle]
pub static mut DKRT_PROVIDERS: [Module; PROVIDER_MAX] = unsafe { core::mem::zeroed() };
pub(super) static mut PROVIDER_PATHS: [[u8; 64]; PROVIDER_MAX] = [[0; 64]; PROVIDER_MAX];
/// The content hash of the file each provider record was loaded from (`Staged::hash`): what the MODULES reply says a running service is, whatever the card holds now.
static mut PROVIDER_HASHES: [u32; PROVIDER_MAX] = [0; PROVIDER_MAX];

/// Is record `rec` a service (a provider record)? The records below `PROVIDER_BASE` are the modules of the selection, the rest are the services the search found: the one
/// place that says where the split is.
pub const fn is_service_rec(rec: usize) -> bool {
    rec >= PROVIDER_BASE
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

/// Test only: every provider record unused.
#[cfg(test)]
pub unsafe fn reset() {
    *addr_of_mut!(DKRT_PROVIDERS) = core::mem::zeroed();
    *addr_of_mut!(PROVIDER_PATHS) = [[0; 64]; PROVIDER_MAX];
    *addr_of_mut!(PROVIDER_HASHES) = [0; PROVIDER_MAX];
}
