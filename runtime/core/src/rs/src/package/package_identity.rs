//! `PackageIdentity`: what the system package says about itself, so that a host judges modules and services by the package and not by the flashed
//! core. It is the last part of a MODULES reply that asks for it (bit 2 of the request's flags). A package older than this ignores the bit, so
//! its reply ends after the records and the host keeps what INFO says.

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
