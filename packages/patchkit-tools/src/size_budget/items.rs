//! The items of the budget and their sizes now, from the built objects. No firmware, no image.

use super::symbols::Sections;
use crate::resident::closure;
use patchkit::devdata::DeviceInfo;
use patchkit::error::*;
use patchkit::module::{Library, LibrarySource, Module, library_with};
use std::collections::BTreeMap;
use std::path::Path;

pub struct Item {
    pub bytes: i64,
    /// The objects the bytes come from, as repository paths, and what of them counts.
    pub objects: Vec<String>,
    pub sections: Sections,
}

pub type Items = BTreeMap<String, Item>;

/// The repository path of the object `path` of module `m`.
fn repo_path(root: &Path, m: &Module, path: &str) -> String {
    let full = m.dir.join(path);
    let full = full.canonicalize().unwrap_or(full);
    let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    full.strip_prefix(&root)
        .unwrap_or(&full)
        .to_string_lossy()
        .into_owned()
}

fn on(devices: &[String], device: &str) -> bool {
    devices.is_empty() || devices.iter().any(|d| d == device)
}

/// Every device digikit builds for, with the roots of its flashed set. One without the set fails: it would go unmeasured.
fn flashed_sets() -> Result<Vec<(&'static DeviceInfo, &'static [String])>> {
    patchkit::devdata::all()
        .iter()
        .filter(|info| info.digikit_id.is_some())
        .map(|info| {
            let roots = info.patch_set("device").map_err(|e| {
                err!("size-budget: {e}: add `device = [...]` under [patch_sets] of its devices/*.toml")
            })?;
            Ok((info, roots))
        })
        .collect()
}

fn load(root: &Path, only: &[String]) -> Result<Library> {
    library_with(root, &LibrarySource::default(), false, Some(only))
}

/// `flashed/DEV/image` and `/bss`: every object of the resident set (the `device` patch set, which the Firmware page flashes).
fn flashed(root: &Path, lib: &Library, items: &mut Items) -> Result<()> {
    for (info, roots) in flashed_sets()? {
        let dev = info.short.as_str();
        let ids = closure(lib, info, roots)?;
        let (mut image, mut bss, mut objects) = (0, 0, vec![]);
        for id in &ids {
            let m = lib.get(id).ok_or_else(|| err!("no module {id}"))?;
            for (o, r) in m.objects.iter().zip(&m.manifest.object) {
                if !on(&r.devices, dev) {
                    continue;
                }
                for s in &o.sections {
                    if s.kind == "bss" {
                        bss += i64::from(s.size);
                    } else {
                        image += i64::from(s.size);
                    }
                }
                objects.push(repo_path(root, m, &r.path));
            }
        }
        for (part, bytes, sections) in [
            ("image", image, Sections::Image),
            ("bss", bss, Sections::Bss),
        ] {
            items.insert(
                format!("flashed/{dev}/{part}"),
                Item {
                    bytes,
                    objects: objects.clone(),
                    sections,
                },
            );
        }
    }
    Ok(())
}

/// `package/image` and `/bss`: what stage 1 places, from the body header of the linked package.
fn package(root: &Path, items: &mut Items) -> Result<()> {
    let object = "runtime/core/build/package.dko.json";
    let artifact = patchkit::syspkg::build_from_runtime_object(root, &root.join(object))?;
    let body = dkrt_sdk::syspkg::body::BodyHeader::decode(
        &artifact.bytes()[dkrt_sdk::syspkg::HEADER_BYTES..],
    )
    .map_err(|e| err!("system package body: {e:?}"))?;
    let objects: Vec<String> = std::iter::once(object)
        .chain(patchkit::syspkg::PACKAGE_PARTS)
        .map(String::from)
        .collect();
    for (part, bytes, sections) in [
        ("image", body.image, Sections::Image),
        ("bss", body.bss, Sections::Bss),
    ] {
        items.insert(
            format!("package/{part}"),
            Item {
                bytes: i64::from(bytes),
                objects: objects.clone(),
                sections,
            },
        );
    }
    Ok(())
}

/// Every service a module declares (`role = "service"`), test fixtures (`category = "test"`, tools/nx `isFixture`) apart.
fn services(lib: &Library) -> Vec<String> {
    lib.modules
        .iter()
        .filter(|m| m.manifest.module.service.is_some() && m.manifest.module.category != "test")
        .map(|m| m.id().to_string())
        .collect()
}

/// `service/NAME`: the largest of its `.dks` files (one per device), packed in memory as its `pack` target packs it.
fn service_files(root: &Path, lib: &Library, items: &mut Items) -> Result<()> {
    let ports = patchkit::port::Registry::from_dir(&root.join("ports"))?;
    for id in services(lib) {
        let m = lib.get(&id).ok_or_else(|| err!("no module {id}"))?;
        let name = id.rsplit('/').next().unwrap_or(&id);
        // the devices of its `pack` target (tools/nx/module-manifests.mjs `packDevices`): its `ports`, else what `[targets]` lists
        let ports_of = &m.manifest.module.ports;
        let firmwares: Vec<&str> = if ports_of.is_empty() {
            m.manifest.targets.keys().map(String::as_str).collect()
        } else {
            ports_of.iter().map(String::as_str).collect()
        };
        for dev in patchkit::port::target_devices(firmwares) {
            let options = patchkit::pack::PackOptions {
                device: Some(dev.clone()),
                ports: Some(Ok(ports.clone())),
                ..Default::default()
            };
            let packed = patchkit::pack::pack_module(lib, &id, &options)?;
            let objects = m
                .objects
                .iter()
                .zip(&m.manifest.object)
                .filter(|(_, r)| on(&r.devices, &dev))
                .map(|(_, r)| repo_path(root, m, &r.path))
                .collect();
            let file = Item {
                bytes: packed.bytes.len() as i64,
                objects,
                sections: Sections::All,
            };
            let key = format!("service/{name}");
            if items.get(&key).is_none_or(|i| i.bytes < file.bytes) {
                items.insert(key, file);
            }
        }
    }
    Ok(())
}

pub fn measure(root: &Path) -> Result<Items> {
    // the first load builds no content module; it says which modules the items name
    let first = load(root, &[])?;
    let mut ids = services(&first);
    for (info, roots) in flashed_sets()? {
        ids.extend(closure(&first, info, roots)?);
    }
    ids.sort();
    ids.dedup();
    let lib = load(root, &ids)?;
    let mut items = Items::new();
    flashed(root, &lib, &mut items)?;
    package(root, &mut items)?;
    service_files(root, &lib, &mut items)?;
    Ok(items)
}
