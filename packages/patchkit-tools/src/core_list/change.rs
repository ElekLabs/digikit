//! The decisions of the core list: whether a built flashed part matches its record, and the record that a declaration writes.

use patchkit_contract::core_list::CoreList;

/// A built flashed part: what a record is compared with.
pub(super) struct Built {
    /// The hash of the inputs.
    pub hash: String,
    /// The names of its cores, one per port whose stock firmware is at hand.
    pub names: Vec<String>,
    /// The ports it is built for whose stock firmware is missing.
    pub unnamed: Vec<String>,
}

/// What a developer says about a changed flashed part.
pub(super) enum Declaration {
    /// The package needs it: the list starts anew.
    NeedsThisCore,
    /// The package still runs on the listed cores: why. The oldest core test on the emulator is its proof.
    StillRuns(String),
}

/// Why `built` does not match `record`; none when it does.
pub(super) fn mismatch(record: Option<&CoreList>, built: &Built) -> Option<&'static str> {
    let Some(record) = record else {
        return Some("it has no record");
    };
    if record.hash != built.hash {
        Some("the flashed part changed")
    } else if built.names.iter().any(|n| !record.cores.contains(n)) {
        Some("the flashed part changed: its core is not in the list")
    } else {
        None
    }
}

/// The record after `declaration`, or why it is refused. `head` is the commit of `built`: with `needs-this-core` it becomes the oldest.
pub(super) fn declare(
    record: Option<&CoreList>,
    built: &Built,
    head: &str,
    declaration: &Declaration,
) -> Result<CoreList, String> {
    if let Some(port) = built.unnamed.first() {
        return Err(format!(
            "the stock firmware of {port} is not in firmware/: its core cannot be named"
        ));
    }
    let mut out = match (declaration, record) {
        (Declaration::NeedsThisCore, _) => CoreList {
            oldest: head.to_string(),
            ..CoreList::default()
        },
        (Declaration::StillRuns(reason), Some(record)) => {
            if reason.trim().is_empty() {
                return Err("`still-runs` needs a reason".into());
            }
            CoreList {
                reason: Some(reason.clone()),
                ..record.clone()
            }
        }
        (Declaration::StillRuns(_), None) => {
            return Err("the first record must be `needs-this-core`".into());
        }
    };
    out.hash = built.hash.clone();
    for name in &built.names {
        if !out.cores.contains(name) {
            out.cores.push(name.clone());
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
