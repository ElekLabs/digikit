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
    Needed,
    /// The package runs without it and users benefit: an older core is offered a flash, with this text.
    Offered(String),
    /// The package runs without it and no user notices: nothing is shown; why.
    Silent(String),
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
    let (text, offered) = match declaration {
        Declaration::Needed => {
            return Ok(FlashFloor {
                floor: built.version.clone(),
                offered: built.version.clone(),
                table: built.table.clone(),
                hash: built.hash.clone(),
                offer: None,
                reason: None,
            });
        }
        Declaration::Offered(text) => (text, true),
        Declaration::Silent(reason) => (reason, false),
    };
    let record = record.ok_or("the first record must be `needed`")?;
    if record.table != built.table {
        return Err("the resident table version changed: the package needs this core (`needed`)");
    }
    if text.trim().is_empty() {
        return Err("`offered` and `silent` need a text");
    }
    let mut next = FlashFloor {
        hash: built.hash.clone(),
        ..record.clone()
    };
    if offered {
        next.offered = built.version.clone();
        next.offer = Some(text.clone());
    } else {
        next.reason = Some(text.clone());
    }
    Ok(next)
}

#[cfg(test)]
mod tests;
