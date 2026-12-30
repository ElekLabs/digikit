//! `FlashFloor`: the record `[flash.DEVICE]` of `sdk/decl/runtime.toml`, how old a flashed core today's system package runs on. The one owner of
//! its form: the flash advice reads it, and `patchkit-tools flash-floor` checks and writes it.

use crate::error::*;
use dkdecl::Decl;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The file of `sdk/decl/` that holds the records, at its end.
pub const FILE: &str = "runtime.toml";

/// The first line of the records in [`FILE`]: everything from it on is written by [`rewrite`].
const HEADER: &str = "# The flash floor (docs/DEVELOPMENT.md \"When the flashed part changes\"). Written by `patchkit-tools flash-floor declare`; do not edit by hand.\n";

/// One device's record: what its flashed part is, and how new a core today's system package needs beyond the resident table version (which
/// the package and the core state themselves). The revision rises with each flashed change declared `needed`: what the table cannot say (a
/// patched site, a hook, a flashed table). A core's identity record holds it; a core without the record is revision 0.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct FlashFloor {
    /// The lowest core revision that the package runs on (the newest `needed`).
    pub revision: u32,
    /// The hash of the flashed part's inputs without the core's identity record: what a machine with no firmware can compare.
    pub hash: String,
    /// The hash of what is flashed, by port: every site that the patch writes in that stock firmware.
    #[serde(default)]
    pub images: BTreeMap<String, String>,
    /// Why the newest `silent` change needs no flash, for developers.
    #[serde(default)]
    pub reason: Option<String>,
}

/// The records by device short name (`dt2`, `dn2`, `st`).
pub type FlashFloors = BTreeMap<String, FlashFloor>;

/// The core revision of this source tree: what the next built core reports.
pub fn core_revision(floors: &FlashFloors) -> u32 {
    floors
        .values()
        .map(|f| f.revision)
        .max()
        .unwrap_or(0)
}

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
    let quoted = |s: &str| toml::Value::from(s).to_string();
    for (device, f) in floors {
        out.push_str(&format!(
            "[flash.{device}]\nrevision = {}\nhash = {}\n",
            f.revision,
            quoted(&f.hash)
        ));
        let images: Vec<String> = f
            .images
            .iter()
            .map(|(port, hash)| format!("{} = {}", quoted(port), quoted(hash)))
            .collect();
        out.push_str(&format!("images = {{ {} }}\n", images.join(", ")));
        if let Some(reason) = &f.reason {
            out.push_str(&format!("reason = {}\n", quoted(reason)));
        }
    }
    out
}

#[cfg(test)]
mod tests;
