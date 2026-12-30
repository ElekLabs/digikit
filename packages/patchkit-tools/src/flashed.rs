//! The flashed set: the modules whose objects the Firmware page flashes, for each device digikit builds for (the `device` patch set of its
//! device file and what it requires). The one list: the size budget measures it and the flash floor hashes it.

use patchkit::resident::closure;
use patchkit::devdata::DeviceInfo;
use patchkit::error::*;
use patchkit::module::{Library, LibrarySource, Module, library_with};
use std::path::Path;

/// Every device digikit builds for, with the roots of its flashed set. One without the set fails: it would go unchecked.
pub fn roots() -> Result<Vec<(&'static DeviceInfo, &'static [String])>> {
    patchkit::devdata::all()
        .iter()
        .filter(|info| info.digikit_id.is_some())
        .map(|info| {
            let roots = info.patch_set("device").map_err(|e| {
                err!("{e}: add `device = [...]` under [patch_sets] of its devices/*.toml")
            })?;
            Ok((info, roots))
        })
        .collect()
}

/// The devices a service is packed for: those of its `pack` target (tools/nx/module-manifests.mjs `packDevices`): its `ports`, else what
/// `[targets]` lists.
pub fn pack_devices(m: &Module) -> Vec<String> {
    let ports = &m.manifest.module.ports;
    let firmwares: Vec<&str> = if ports.is_empty() {
        m.manifest.targets.keys().map(String::as_str).collect()
    } else {
        ports.iter().map(String::as_str).collect()
    };
    patchkit::port::target_devices(firmwares)
}

/// The library with the objects of `only` built or read; the other content modules are not built.
pub fn load(root: &Path, only: &[String]) -> Result<Library> {
    library_with(root, &LibrarySource::default(), false, Some(only))
}

/// The module ids of the flashed set of `info`.
pub fn ids(lib: &Library, info: &DeviceInfo, roots: &[String]) -> Result<Vec<String>> {
    closure(lib, info, roots)
}
