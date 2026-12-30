//! The decisions of the flash floor: whether a built flashed part matches its record, and the record that a declaration writes.

use patchkit_contract::flash_floor::FlashFloor;
use std::collections::BTreeMap;

/// A built flashed part: what a record is compared with.
pub(super) struct Built {
    pub hash: String,
    /// The hash of what is flashed, for each port whose stock firmware is at hand.
    pub images: BTreeMap<String, String>,
}

/// What a developer says about a changed flashed part.
pub(super) enum Declaration {
    /// The package needs it: older cores need a flash.
    Needed,
    /// The package runs without it: no flash; why. The floor test on the emulator is its proof.
    Silent(String),
}

/// Why `built` does not match `record`; none when it does.
pub(super) fn mismatch(record: Option<&FlashFloor>, built: &Built) -> Option<&'static str> {
    let Some(record) = record else {
        return Some("it has no record");
    };
    if record.hash != built.hash {
        Some("the flashed part changed")
    } else if built
        .images
        .iter()
        .any(|(port, hash)| record.images.get(port) != Some(hash))
    {
        Some("the flashed image changed")
    } else {
        None
    }
}

/// The record after `declaration`, or why it is refused. `next` is the core revision that no built core has yet: a `needed` change takes
/// it, so that two cores of one version with different flashed parts are told apart.
pub(super) fn declare(
    record: Option<&FlashFloor>,
    built: &Built,
    next: u32,
    declaration: &Declaration,
) -> Result<FlashFloor, String> {
    let Some(record) = record else {
        return match declaration {
            Declaration::Needed => Ok(FlashFloor {
                hash: built.hash.clone(),
                images: built.images.clone(),
                ..FlashFloor::default()
            }),
            Declaration::Silent(_) => Err("the first record must be `needed`".into()),
        };
    };
    if let Some(port) = record
        .images
        .keys()
        .find(|port| !built.images.contains_key(*port))
    {
        return Err(format!(
            "the stock firmware of {port} is not in firmware/: its image cannot be hashed"
        ));
    }
    let mut out = FlashFloor {
        hash: built.hash.clone(),
        images: built.images.clone(),
        ..record.clone()
    };
    match declaration {
        Declaration::Needed => out.revision = next,
        Declaration::Silent(reason) => {
            if reason.trim().is_empty() {
                return Err("`silent` needs a reason".into());
            }
            out.reason = Some(reason.clone());
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
