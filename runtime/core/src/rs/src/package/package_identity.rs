//! `PackageIdentity`: what the system package says about itself, so that a host judges modules and services by the package and not by the flashed
//! core. It is the last part of a MODULES reply that asks for it (bit 2 of the request's flags). A package older than this ignores the bit, so
//! its reply ends after the records and the host keeps what INFO says.

use dkrt_abi::resident::{RESIDENT_MAJOR, RESIDENT_MINOR};

/// The resident table version this package was built against, `major << 16 | minor`.
pub(crate) const TABLE: u32 = (RESIDENT_MAJOR as u32) << 16 | RESIDENT_MINOR as u32;

pub(crate) struct PackageIdentity {
    version: u32,
    svc_abi: u32,
    table: u32,
}

impl PackageIdentity {
    /// The identity of this build.
    pub(crate) const THIS: PackageIdentity =
        PackageIdentity::new(dkrt_sdk::RUNTIME_VERSION, dkrt_abi::service::SVC_ABI, TABLE);

    /// `u32 version, u32 svc_abi, u16 table major, u16 table minor`.
    pub(crate) const BYTES: usize = 12;

    pub(crate) const fn new(version: u32, svc_abi: u32, table: u32) -> PackageIdentity {
        PackageIdentity {
            version,
            svc_abi,
            table,
        }
    }

    pub(crate) fn write(&self, out: &mut [u8; Self::BYTES]) {
        out[..4].copy_from_slice(&self.version.to_be_bytes());
        out[4..8].copy_from_slice(&self.svc_abi.to_be_bytes());
        out[8..].copy_from_slice(&self.table.to_be_bytes());
    }
}

#[cfg(test)]
mod tests;
