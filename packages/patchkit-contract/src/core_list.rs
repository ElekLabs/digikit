//! `CoreList`: the record `[cores.DEVICE]` of `sdk/decl/runtime.toml`, the flashed cores that today's system package runs on. The one owner of
//! its form: the package's envelope carries the list, and `patchkit-tools core-list` checks and writes it.

use crate::error::*;
use dkdecl::Decl;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The file of `sdk/decl/` that holds the records, at its end.
pub const FILE: &str = "runtime.toml";

/// The first line of the records in [`FILE`]: everything from it on is written by [`rewrite`].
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

#[derive(Deserialize)]
struct File {
    #[serde(default)]
    cores: CoreLists,
}

/// The records of the contract `decl`.
pub fn read(decl: &Decl) -> Result<CoreLists> {
    let text = decl
        .file(FILE)
        .ok_or_else(|| err!("sdk/decl/{FILE} is missing"))?;
    let file: File = toml::from_str(text).map_err(|e| err!("sdk/decl/{FILE}: {e}"))?;
    Ok(file.cores)
}

/// The text of [`FILE`] with `lists` as its records.
pub fn rewrite(text: &str, lists: &CoreLists) -> String {
    let kept = text.find(HEADER).map_or(text, |at| &text[..at]);
    let mut out = format!("{}\n\n{HEADER}", kept.trim_end());
    let quoted = |s: &str| toml::Value::from(s).to_string();
    for (device, list) in lists {
        let cores: Vec<String> = list.cores.iter().map(|c| quoted(c)).collect();
        out.push_str(&format!(
            "[cores.{device}]\noldest = {}\ncores = [{}]\nhash = {}\n",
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
