//! `BuildIdentity`: the one record of the resident core that says which release it is and what it flashes. A release changes its version
//! words and, the flashed part being otherwise the same, nothing else: the core's name and the hash of what it was built from are computed
//! without this record (`patchkit::core_name`, `patchkit::built_from`), and patchkit writes both into it. So the resident code reads the words from memory through [`version`],
//! [`svc_abi`], [`name`] and [`built`] and never folds them into an instruction; `core-list-proof` fails when one is found elsewhere.

use core::ptr::{addr_of, read_volatile};

#[repr(C)]
pub struct BuildIdentity {
    version: u32,
    svc_abi: u32,
    /// Zero in the object; patchkit writes the core's name into the image.
    name: [u32; 2],
    /// As `name`.
    built: [u32; 2],
}

/// The name of the symbol is patchkit's: it finds the record by it.
#[no_mangle]
pub static DKRT_IDENTITY: BuildIdentity = BuildIdentity {
    version: dkrt_sdk::RUNTIME_VERSION,
    svc_abi: dkrt_abi::service::SVC_ABI,
    name: [0; 2],
    built: [0; 2],
};

/// The runtime version, packed `major << 16 | minor << 8 | patch`.
pub(crate) fn version() -> u32 {
    unsafe { read_volatile(addr_of!(DKRT_IDENTITY.version)) }
}

/// The ABI fingerprint of interfaces B and C.
pub(crate) fn svc_abi() -> u32 {
    unsafe { read_volatile(addr_of!(DKRT_IDENTITY.svc_abi)) }
}

/// What this core is, by content.
pub(crate) fn name() -> [u32; 2] {
    unsafe { read_volatile(addr_of!(DKRT_IDENTITY.name)) }
}

/// The hash of what this core was built from.
pub(crate) fn built() -> [u32; 2] {
    unsafe { read_volatile(addr_of!(DKRT_IDENTITY.built)) }
}
