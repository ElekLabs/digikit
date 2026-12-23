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
        let mut hooks = vec![];
        for h in &m.hooks {
            let devices =
                entry_devices(&format!("{id}: [[hook]] {:?}", h.name), &h.devices, &h.when)?;
            hooks.push(Take::new(h.name.clone(), devices, h.optional));
        }
        let mut patches = vec![];
        for p in &m.patches {
            let devices = entry_devices(
                &format!("{id}: [[patch]] {:?}", p.name),
                &p.devices,
                &p.when,
            )?;
            patches.push(Take::new(p.name.clone(), devices, false));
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
            // `[targets]` names the ports of a service; a fixture names them with `ports`
            target_ids: if m.targets.is_empty() {
                m.module.ports.clone()
            } else {
                m.targets.keys().cloned().collect()
            },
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

    /// Does the service have a take that the rule must check against ports? An all-`optional` service has none.
    pub fn needs_ports(&self) -> bool {
        self.hooks.iter().any(|t| !t.optional())
            || !self.patches.is_empty()
            || !self.firmware.is_empty()
    }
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
