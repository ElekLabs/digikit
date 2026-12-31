//! `PackageIdentity`: what the system package says about itself, so that a host judges modules and services by the package and not by the flashed
//! core. It is the last part of a MODULES reply that asks for it (bit 2 of the request's flags). A package older than this ignores the bit, so
//! its reply ends after the records and the host keeps what INFO says.
//!
//! With bit 3 the identity ends with the content hash of the file that runs, so a host knows whether the package on the card is the running one.

use crate::package::resident::store;
use core::sync::atomic::{AtomicU32, Ordering};

/// The file that stage 1 places (`stage1::PACKAGE_PATH`; a test holds them equal).
const FILE: &[u8] = b"digikit/system.dksp\0";

/// The content hash of the file at this package's start: the card may hold another one later.
static FILE_HASH: AtomicU32 = AtomicU32::new(0);

/// Read the hash of the running package's file. Once, when the package starts.
#[cfg_attr(not(feature = "package-image"), allow(dead_code))]
pub(crate) unsafe fn note_file() {
    if let Ok(found) = store::find(FILE.as_ptr()) {
        let [a, b, c, d, ..] = found.sha;
        FILE_HASH.store(u32::from_be_bytes([a, b, c, d]), Ordering::Relaxed);
    }
}

pub(crate) struct PackageIdentity {
    version: u32,
    svc_abi: u32,
}

impl PackageIdentity {
    /// The identity of this build.
    pub(crate) const THIS: PackageIdentity =
        PackageIdentity::new(dkrt_sdk::RUNTIME_VERSION, dkrt_abi::service::SVC_ABI);

    /// `u32 version, u32 svc_abi`.
    pub(crate) const BYTES: usize = 8;

    /// The hash of the file, after them.
    pub(crate) const FILE_BYTES: usize = 4;

    pub(crate) fn write_file(out: &mut [u8; Self::FILE_BYTES]) {
        *out = FILE_HASH.load(Ordering::Relaxed).to_be_bytes();
    }

    pub(crate) const fn new(version: u32, svc_abi: u32) -> PackageIdentity {
        PackageIdentity { version, svc_abi }
    }

    pub(crate) fn write(&self, out: &mut [u8; Self::BYTES]) {
        out[..4].copy_from_slice(&self.version.to_be_bytes());
        out[4..].copy_from_slice(&self.svc_abi.to_be_bytes());
    }
}

#[cfg(test)]
mod tests;
