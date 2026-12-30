//! The envelope of a system package: what a host needs beside the card file to decide about an update.
//!
//! ```text
//! u32be package version  "DKFL"  u32be length  the package's flash facts (JSON)  the package file
//! ```
//!
//! The facts are what the package needs of a flashed core: the resident table version it was built against (from its header) and, per device,
//! the lowest core revision (`[flash.DEVICE]` of sdk/decl/runtime.toml of the same tree). A host older than the package so decides by the
//! package. An envelope without them (the older form) has the package right after the version: a flash is needed.

use patchkit_contract::flash_floor::FlashFloors;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What a system package needs of a flashed core.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct PackageFacts {
    /// The resident table version the package was built against: (major, minor).
    pub table: (u16, u16),
    /// The lowest core revision, by device short name.
    pub revision: BTreeMap<String, u32>,
}

const MAGIC: &[u8; 4] = b"DKFL";

/// The facts of a package built against the resident table `table` from the records `floors`, as JSON.
pub fn facts(floors: &FlashFloors, table: (u16, u16)) -> Option<String> {
    let revision = floors
        .iter()
        .map(|(device, f)| (device.clone(), f.revision))
        .collect();
    serde_json::to_string(&PackageFacts { table, revision }).ok()
}

/// The envelope of `package`.
pub fn seal(version: u32, facts: Option<&str>, package: &[u8]) -> Vec<u8> {
    let mut out = version.to_be_bytes().to_vec();
    if let Some(facts) = facts {
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&(facts.len() as u32).to_be_bytes());
        out.extend_from_slice(facts.as_bytes());
    }
    out.extend_from_slice(package);
    out
}

/// The package file in `envelope`.
pub fn package_of(envelope: &[u8]) -> Option<&[u8]> {
    let rest = envelope.get(4..)?;
    match rest.strip_prefix(MAGIC) {
        Some(tail) => {
            let length = u32::from_be_bytes(*tail.first_chunk::<4>()?) as usize;
            tail.get(4 + length..)
        }
        None => Some(rest),
    }
}

#[cfg(test)]
mod tests;
