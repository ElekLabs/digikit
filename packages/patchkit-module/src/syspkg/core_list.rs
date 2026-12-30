//! `CoreList`: the flashed cores that today's system package runs on, per device (`cores.toml` beside this file). The one owner of its form:
//! the package's envelope carries the list, the install rule asks it, and `patchkit-tools core-list` checks and writes it.

use crate::error::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// The records, from the repository root.
pub const FILE: &str = "packages/patchkit-module/src/syspkg/cores.toml";

const HEADER: &str = "# The cores that the system package runs on (docs/DEVELOPMENT.md \"When the flashed part changes\"). Written by `mise run cores:declare`; do not edit by hand.\n";

/// One device's record.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CoreList {
    /// The commit that built the first core of the list: the core of the oldest core image (tools/nx/oldest-core-image.mjs).
    pub oldest: String,
    /// The cores, oldest first: the name that a core reports (`patchkit_apply::core_name`), or the version of a release whose core
    /// reports none.
    pub cores: Vec<String>,
    /// The hash of the flashed part's inputs without the core's identity record. It decides nothing on a host: it lets a machine with no
    /// stock firmware see that the flashed part changed.
    pub hash: String,
    /// Why the newest `still-runs` change needs no flash, for developers.
    #[serde(default)]
    pub reason: Option<String>,
}

/// The records by device short name (`dt2`, `dn2`, `st`).
pub type CoreLists = BTreeMap<String, CoreList>;

/// The records of the repository at `root`.
pub fn read(root: &Path) -> Result<CoreLists> {
    let text = std::fs::read_to_string(root.join(FILE)).map_err(|e| err!("{FILE}: {e}"))?;
    parse(&text)
}

fn parse(text: &str) -> Result<CoreLists> {
    toml::from_str(text).map_err(|e| err!("{FILE}: {e}"))
}

/// Writes `lists` as the records of the repository at `root`.
pub fn write(root: &Path, lists: &CoreLists) -> Result<()> {
    std::fs::write(root.join(FILE), text(lists)).map_err(|e| err!("{FILE}: {e}"))
}

fn text(lists: &CoreLists) -> String {
    let mut out = HEADER.to_string();
    let quoted = |s: &str| toml::Value::from(s).to_string();
    for (device, list) in lists {
        let cores: Vec<String> = list.cores.iter().map(|c| quoted(c)).collect();
        out.push_str(&format!(
            "[{device}]\noldest = {}\ncores = [{}]\nhash = {}\n",
            quoted(&list.oldest),
            cores.join(", "),
            quoted(&list.hash)
        ));
        if let Some(reason) = &list.reason {
            out.push_str(&format!("reason = {}\n", quoted(reason)));
        }
    }
    out
}

#[cfg(test)]
mod tests;
