//! The decisions of the flash floor: whether a built flashed part matches its record, and the record that a declaration writes.

use patchkit_contract::flash_floor::FlashFloor;

/// A built flashed part: what a record is compared with.
pub(super) struct Built {
    pub version: String,
    pub table: String,
    pub hash: String,
}

/// What a developer says about a changed flashed part.
pub(super) enum Declaration {
    /// The package of this version needs it: the floor becomes this version.
    Required,
    /// The package runs without it: the floor stays; why.
    Optional(String),
}

/// Why `built` does not match `record`; none when it does.
pub(super) fn mismatch(record: Option<&FlashFloor>, built: &Built) -> Option<&'static str> {
    match record {
        None => Some("it has no record"),
        Some(r) if r.table != built.table => Some("the resident table version changed"),
        Some(r) if r.hash != built.hash => Some("the flashed part changed"),
        Some(_) => None,
    }
}

/// The record after `declaration`, or why it is refused.
pub(super) fn declare(
    record: Option<&FlashFloor>,
    built: &Built,
    declaration: &Declaration,
) -> Result<FlashFloor, &'static str> {
    match declaration {
        Declaration::Required => Ok(FlashFloor {
            floor: built.version.clone(),
            offered: built.version.clone(),
            table: built.table.clone(),
            hash: built.hash.clone(),
            reason: None,
        }),
        Declaration::Optional(reason) => {
            let record = record.ok_or("the first record must be --required")?;
            if record.table != built.table {
                return Err("the resident table version changed: the package needs this core (--required)");
            }
            if reason.trim().is_empty() {
                return Err("--optional needs a reason");
            }
            Ok(FlashFloor {
                offered: built.version.clone(),
                hash: built.hash.clone(),
                reason: Some(reason.clone()),
                ..record.clone()
            })
        }
    }
}

#[cfg(test)]
mod tests;
