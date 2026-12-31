//! `ModulesRequest`: the body of a MODULES request and the rules that follow from it, so that the reply's encoder knows no form. Two forms share one command:
//!
//! - The old form (`u8 start`, and bit 0 of a second byte for the services) lists the first `SERVICE_RECORD_BASE` module records and the services at `SERVICE_RECORD_BASE + slot`: what
//!   a host built before the module limit rose to `REC_CEIL` decodes. A module record past the eighth is not in its reply.
//! - The kinds form (bit 1 of the second byte, capability `PAGED_LISTS`) lists every module record and, with bit 0, every service. The index of a record is its record number
//!   (a service is `PROVIDER_BASE + slot`) and each record carries a `u8 kind` after its index, so a host needs no base to tell a service from a module.
//!
//! `start` is a wire index in both: a page holds the listed records whose wire index is at or past it.

use dkrt_abi::{PROVIDER_BASE, REC_MAX};

/// The wire index of the first service in the old form (`[limits.format] service_record_base`).
const SERVICE_RECORD_BASE: usize = dkheader::SERVICE_RECORD_BASE as usize;

/// Bit 0 of the second body byte: list the loaded services after the modules.
const FLAG_SERVICES: u8 = 1;
/// Bit 1 of the second body byte: the kinds form.
const FLAG_KINDS: u8 = 2;
/// Bit 2 of the second body byte: the reply ends with the identity of the system package.
const FLAG_IDENTITY: u8 = 4;
/// Bit 3 of the second body byte, with bit 2: the identity ends with the hash of the package's file.
const FLAG_FILE: u8 = 8;

/// The kind byte of a module record in the kinds form.
pub(crate) const KIND_MODULE: u8 = 0;
/// The kind byte of a service record in the kinds form.
pub(crate) const KIND_SERVICE: u8 = 1;

// a wire index is a byte
const _: () = assert!(REC_MAX <= u8::MAX as usize);
const _: () = assert!(SERVICE_RECORD_BASE + dkrt_sdk::PROVIDER_MAX <= u8::MAX as usize);

/// A parsed MODULES request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ModulesRequest {
    start: usize,
    services: bool,
    kinds: bool,
    identity: bool,
    file: bool,
}

impl ModulesRequest {
    /// The request in `body`; `None` for an empty body (the start byte is required).
    pub(crate) fn parse(body: &[u8]) -> Option<ModulesRequest> {
        let start = *body.first()? as usize;
        let flags = body.get(1).copied().unwrap_or(0);
        Some(ModulesRequest {
            start,
            services: flags & FLAG_SERVICES != 0,
            kinds: flags & FLAG_KINDS != 0,
            identity: flags & FLAG_IDENTITY != 0,
            file: flags & FLAG_FILE != 0,
        })
    }

    /// Does the reply carry the kind byte?
    pub(crate) fn has_kinds(&self) -> bool {
        self.kinds
    }

    /// Does the reply end with the package's identity?
    pub(crate) fn has_identity(&self) -> bool {
        self.identity
    }

    /// Does the identity end with the hash of the package's file?
    pub(crate) fn has_file(&self) -> bool {
        self.identity && self.file
    }

    /// The index of record `rec` on the wire.
    pub(crate) fn wire_index(&self, rec: usize) -> usize {
        if self.kinds || rec < PROVIDER_BASE {
            rec
        } else {
            SERVICE_RECORD_BASE + (rec - PROVIDER_BASE)
        }
    }

    /// Does this form list record `rec` at all (whatever the page)? The old form lists only the first `SERVICE_RECORD_BASE` module records.
    pub(crate) fn lists(&self, rec: usize) -> bool {
        if rec >= PROVIDER_BASE {
            self.services
        } else {
            self.kinds || rec < SERVICE_RECORD_BASE
        }
    }

    /// Is record `rec` on the page that starts at the request's `start`?
    pub(crate) fn on_page(&self, rec: usize) -> bool {
        self.lists(rec) && self.wire_index(rec) >= self.start
    }
}

#[cfg(test)]
mod tests;
