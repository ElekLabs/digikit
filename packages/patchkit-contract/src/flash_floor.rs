//! `FlashFloor`: the record `[flash.DEVICE]` of `sdk/decl/runtime.toml`, how old a flashed core today's system package runs on. The one owner of
//! its form: the flash advice reads it, and `patchkit-tools flash-floor` checks and writes it.

use crate::error::*;
use dkdecl::Decl;
use serde::Deserialize;
use std::collections::BTreeMap;

/// The file of `sdk/decl/` that holds the records, at its end.
pub const FILE: &str = "runtime.toml";

/// The first line of the records in [`FILE`]: everything from it on is written by [`rewrite`].
const HEADER: &str = "# The flash floor (docs/DEVELOPMENT.md \"When the flashed part changes\"). Written by `patchkit-tools flash-floor declare`; do not edit by hand.\n";

/// One device's record. Versions are "major.minor.patch".
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct FlashFloor {
    /// The oldest core that today's package is known to run on.
    pub floor: String,
    /// The version of the newest change declared `offered`: an older core is offered a flash.
    pub offered: String,
    /// The resident table version of the floor's core, "major.minor".
    pub table: String,
    /// The hash of the flashed part without its version words.
    pub hash: String,
    /// The text of that change, for users.
    #[serde(default)]
    pub offer: Option<String>,
    /// Why the newest `silent` change shows users nothing, for developers.
    #[serde(default)]
    pub reason: Option<String>,
}

/// The records by device short name (`dt2`, `dn2`, `st`).
pub type FlashFloors = BTreeMap<String, FlashFloor>;

#[derive(Deserialize)]
struct File {
    #[serde(default)]
    flash: FlashFloors,
}

/// The records of the contract `decl`.
pub fn read(decl: &Decl) -> Result<FlashFloors> {
    let text = decl
        .file(FILE)
        .ok_or_else(|| err!("sdk/decl/{FILE} is missing"))?;
    let file: File = toml::from_str(text).map_err(|e| err!("sdk/decl/{FILE}: {e}"))?;
    Ok(file.flash)
}

/// The text of [`FILE`] with `floors` as its records.
pub fn rewrite(text: &str, floors: &FlashFloors) -> String {
    let kept = text.find(HEADER).map_or(text, |at| &text[..at]);
    let mut out = format!("{}\n\n{HEADER}", kept.trim_end());
    for (device, f) in floors {
        out.push_str(&format!(
            "[flash.{device}]\nfloor = {:?}\noffered = {:?}\ntable = {:?}\nhash = {:?}\n",
            f.floor, f.offered, f.table, f.hash
        ));
        for (key, value) in [("offer", &f.offer), ("reason", &f.reason)] {
            if let Some(value) = value {
                out.push_str(&format!("{key} = {}\n", toml::Value::from(value.as_str())));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests;
