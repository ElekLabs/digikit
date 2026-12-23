//! What a service says it takes from the firmware (`[[hook]]`, `[[patch]]` and `[[firmware]]` of its `module.toml`), read from the manifest alone, and the rule of the missing
//! address (`port::takes_missing_on_ports`) over them. The packer, `patchkit-tools service-check` and the port builder all read a manifest here and check it here.

use crate::error::*;
use crate::module::{Manifest, ModuleRole, entry_devices};
use crate::port::{Registry, Take, TakeKind, takes_missing_on_ports, target_devices};

/// The firmware takes of one service module.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ServiceTakes {
    /// The module id.
    pub id: String,
    /// The port ids of its `[targets]`.
    pub target_ids: Vec<String>,
    /// `[[firmware]]`: the names that only some devices have.
    pub firmware: Vec<Take>,
    /// `[[hook]]`: name, devices and `optional`.
    pub hooks: Vec<Take>,
    /// `[[patch]]`: the patch sites (a site of the port like a hook's), with their devices.
    pub patches: Vec<Take>,
}

impl ServiceTakes {
    /// The takes of a manifest; `None` for a module that is no service (only a service resolves names through the port file, and so can resolve one to 0).
    pub fn of(m: &Manifest) -> Result<Option<ServiceTakes>> {
        if m.module.role != Some(ModuleRole::Service) {
            return Ok(None);
        }
        let id = m.module.id.clone();
        let target_ids = target_ids(m);
        let targeted = target_devices(target_ids.iter().map(String::as_str));
        let mut hooks = vec![];
        for h in &m.hooks {
            let what = format!("{id}: [[hook]] {:?}", h.name);
            if let Some(devices) = take_devices(&what, &h.devices, &h.when, &targeted)? {
                hooks.push(Take::new(h.name.clone(), devices, h.optional));
            }
        }
        let mut patches = vec![];
        for p in &m.patches {
            let what = format!("{id}: [[patch]] {:?}", p.name);
            if let Some(devices) = take_devices(&what, &p.devices, &p.when, &targeted)? {
                patches.push(Take::new(p.name.clone(), devices, false));
            }
        }
        let mut firmware = vec![];
        for f in &m.firmware {
            if f.devices.is_empty() {
                return Err(err!(
                    "{id}: [[firmware]] {:?} needs `devices`: a name that every device has needs no declaration",
                    f.name
                ));
            }
            firmware.push(Take::new(f.name.clone(), f.devices.clone(), false));
        }
        for t in hooks.iter().chain(&patches).chain(&firmware) {
            for d in t.devices() {
                if crate::devdata::by_short(d).is_none() {
                    return Err(err!(
                        "{id}: {:?}: device {d:?} is not one of {}",
                        t.name(),
                        crate::devdata::short_list()
                    ));
                }
            }
        }
        Ok(Some(ServiceTakes {
            id,
            target_ids,
            firmware,
            hooks,
            patches,
        }))
    }

    /// The devices the service is for.
    pub fn devices(&self) -> Vec<String> {
        target_devices(self.target_ids.iter().map(String::as_str))
    }

    /// The lines of the rule of the missing address for this service: its hooks and patch sites, and its names (the `[[firmware]]` declarations and `used`, the names that
    /// `ports/fw` lists for it, which need no declaration when every target has them), each against the committed ports of its targets. Empty: nothing is missing.
    pub fn missing_on_ports<'a>(
        &self,
        reg: &Registry,
        used: impl IntoIterator<Item = &'a str>,
    ) -> Vec<String> {
        let mut names = self.firmware.clone();
        for n in used {
            if !names.iter().any(|t| t.name() == n) {
                names.push(Take::new(n, vec![], false));
            }
        }
        let devices = self.devices();
        let sites: Vec<Take> = self.hooks.iter().chain(&self.patches).cloned().collect();
        [(TakeKind::Name, names), (TakeKind::Hook, sites)]
            .into_iter()
            .flat_map(|(kind, list)| {
                takes_missing_on_ports(kind, &list, &devices, &self.target_ids, reg)
            })
            .map(|l| format!("{}: {l}", self.id))
            .collect()
    }

    /// Does the service have a take that the rule must check against ports? A required hook, any patch site and any `[[firmware]]` name is one, so a patch-only or a
    /// `[[firmware]]`-only service needs ports too; a service whose hooks are all `optional` and that has neither has none (the names its object uses are checked besides, by
    /// the packer).
    pub fn needs_ports(&self) -> bool {
        self.hooks.iter().any(|t| !t.optional())
            || !self.patches.is_empty()
            || !self.firmware.is_empty()
    }
}

/// The port ids a module is built for: its `[targets]` and its `ports` together, each once. The same set that picks the devices of the build (`devgen::targets_device`): a
/// manifest that lists a port in either is built for that port's device, so the rule checks it there.
fn target_ids(m: &Manifest) -> Vec<String> {
    let mut ids: Vec<String> = vec![];
    for id in m.targets.keys().chain(m.module.ports.iter()) {
        if !ids.contains(id) {
            ids.push(id.clone());
        }
    }
    ids
}

/// The devices of one `[[hook]]` or `[[patch]]` entry (`entry_devices`), with a `when` limited to the devices the module is built for: a capability filter names the devices
/// that have the capability, and only those the module targets are in play. A `devices` list is kept as written, so a device outside the targets stays a refusal of the rule.
/// `None`: a `when` that no target device matches, an entry that applies nowhere (an empty list would mean every device).
fn take_devices(
    what: &str,
    devices: &[String],
    when: &Option<std::collections::BTreeMap<String, String>>,
    targeted: &[String],
) -> Result<Option<Vec<String>>> {
    let all = entry_devices(what, devices, when)?;
    if when.is_none() || targeted.is_empty() {
        return Ok(Some(all));
    }
    let limited: Vec<String> = all.into_iter().filter(|d| targeted.contains(d)).collect();
    Ok((!limited.is_empty()).then_some(limited))
}

/// The takes of every service module under the repository's module roots at `root`.
#[cfg(not(target_arch = "wasm32"))]
pub fn read(root: &std::path::Path) -> Result<Vec<ServiceTakes>> {
    use crate::module::{Library, REPO_MODULE_ROOTS};
    let mut out = vec![];
    for dir in REPO_MODULE_ROOTS {
        for p in Library::manifest_paths(&root.join(dir)) {
            let text = std::fs::read_to_string(&p).map_err(|e| err!("{}: {e}", p.display()))?;
            let m: Manifest = toml::from_str(&text).map_err(|e| err!("{}: {e}", p.display()))?;
            out.extend(ServiceTakes::of(&m).map_err(|e| err!("{}: {e}", p.display()))?);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
