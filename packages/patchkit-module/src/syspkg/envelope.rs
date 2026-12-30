//! The envelope of a system package: what a host needs beside the card file to decide about an update.
//!
//! ```text
//! u32be package version  "DKFL"  u32be length  the package's flash facts (JSON)  the package file
//! ```
//!
//! The facts are, per device, what the package was built from (`BuiltFrom`) and the cores that it was declared to run on (`core_list` of the
//! same tree). A host older than the package so decides by the package. An envelope without them (the older form) has the package right after
//! the version: a flash is needed.

use super::core_list::CoreLists;
use crate::error::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What a system package says of the flashed cores, by device short name.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub struct PackageFacts {
    /// The `BuiltFrom` of the flashed part of the tree that the package was built from.
    #[serde(default)]
    pub built: BTreeMap<String, String>,
    /// The cores it was declared to run on.
    #[serde(default)]
    pub cores: BTreeMap<String, Vec<String>>,
}

const MAGIC: &[u8; 4] = b"DKFL";

/// The facts of a package of the tree with the records `lists`, built from `built`, as JSON.
pub fn facts(lists: &CoreLists, built: BTreeMap<String, String>) -> Result<String> {
    let cores = lists
        .iter()
        .map(|(device, list)| (device.clone(), list.cores.clone()))
        .collect();
    serde_json::to_string(&PackageFacts { built, cores })
        .map_err(|e| err!("the system package's flash facts: {e}"))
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
