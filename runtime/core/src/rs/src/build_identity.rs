//! `BuildIdentity`: the one record of the resident core that says which release it is. A release changes these words and, the flashed part
//! being otherwise the same, nothing else: the flash floor hashes the core without this symbol (`patchkit-tools flash-floor`). So the resident
//! code reads them from memory through [`version`] and [`svc_abi`] and never folds them into an instruction; `flash-floor-proof` fails when one
//! is found elsewhere.

use core::ptr::{addr_of, read_volatile};
use dkrt_abi::resident::{RESIDENT_MAJOR, RESIDENT_MINOR};

#[repr(C)]
pub struct BuildIdentity {
    version: u32,
    svc_abi: u32,
    revision: u32,
    table: u32,
}

/// The name is the flash floor's: it zeroes the symbol of this name.
#[no_mangle]
pub static DKRT_IDENTITY: BuildIdentity = BuildIdentity {
    version: dkrt_sdk::RUNTIME_VERSION,
    svc_abi: dkrt_abi::service::SVC_ABI,
    revision: dkrt_sdk::CORE_REVISION,
    table: (RESIDENT_MAJOR as u32) << 16 | RESIDENT_MINOR as u32,
};

/// The runtime version, packed `major << 16 | minor << 8 | patch`.
pub(crate) fn version() -> u32 {
    unsafe { read_volatile(addr_of!(DKRT_IDENTITY.version)) }
}

/// The ABI fingerprint of interfaces B and C.
pub(crate) fn svc_abi() -> u32 {
    unsafe { read_volatile(addr_of!(DKRT_IDENTITY.svc_abi)) }
}

/// The core revision: rises with each flashed change that older cores lack (the flash floor).
pub(crate) fn revision() -> u32 {
    unsafe { read_volatile(addr_of!(DKRT_IDENTITY.revision)) }
}

/// The resident table version, `major << 16 | minor`: what a host compares with the package's, as stage 1 does.
pub(crate) fn table() -> u32 {
    unsafe { read_volatile(addr_of!(DKRT_IDENTITY.table)) }
}
