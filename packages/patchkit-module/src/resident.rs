//! The resident module set of an image: a patch set's roots with their `requires`, plus what a device rule adds. `size`,
//! `size-budget`, `BuiltFrom` and the core's name take the same set.

use patchkit_firmware::devdata::DeviceInfo;
use patchkit_firmware::error::Result;
use crate::module::Library;

/// The `requires` closure of `ids`, plus the modules a device rule (`needed_when`) makes mandatory beside a module of it
/// (`apply` only checks that rule, it does not add the modules).
pub fn closure(lib: &Library, info: &DeviceInfo, ids: &[String]) -> Result<Vec<String>> {
    let mut all = lib.with_requires(ids)?.0;
    loop {
        let more: Vec<String> = lib
            .modules
            .iter()
            .filter(|m| !all.iter().any(|a| a == m.id()))
            .filter(|m| {
                m.manifest.module.needed_when.iter().any(|nw| {
                    info.switches.get(&nw.switch).copied().unwrap_or(false)
                        && all.contains(&nw.with)
                })
            })
            .map(|m| m.id().to_string())
            .collect();
        if more.is_empty() {
            return Ok(all);
        }
        all = lib.with_requires(&[all, more].concat())?.0;
    }
}
