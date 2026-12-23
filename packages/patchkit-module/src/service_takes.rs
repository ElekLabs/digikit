//! What each service says it takes from the firmware (`[[hook]]` and `[[firmware]]` of its `module.toml`), read without objects, for the rule of the missing address
//! (`port::takes_missing_on_ports`) in the port builder.

use crate::error::*;
use crate::module::{Library, Manifest, entry_devices};
use std::path::Path;

/// The firmware takes of one module.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ServiceTakes {
    /// The module id.
    pub id: String,
    /// The port ids of its `[targets]`.
    pub target_ids: Vec<String>,
    /// `[[firmware]]`: name and devices.
    pub firmware: Vec<(String, Vec<String>)>,
    /// `[[hook]]`: name, devices and `optional`.
    pub hooks: Vec<(String, Vec<String>, bool)>,
}

impl ServiceTakes {
    /// The takes of one `module.toml` text.
    pub fn parse(text: &str) -> Result<ServiceTakes> {
        let m: Manifest = toml::from_str(text).map_err(|e| err!("module.toml: {e}"))?;
        let id = m.module.id.clone();
        let mut hooks = vec![];
        for h in &m.hooks {
            let devices =
                entry_devices(&format!("{id}: [[hook]] {:?}", h.name), &h.devices, &h.when)?;
            hooks.push((h.name.clone(), devices, h.optional));
        }
        let mut firmware = vec![];
        for f in &m.firmware {
            if f.devices.is_empty() {
                return Err(err!(
                    "{id}: [[firmware]] {:?} needs `devices`: a name that every device has needs no declaration",
                    f.name
                ));
            }
            for d in &f.devices {
                if crate::devdata::by_short(d).is_none() {
                    return Err(err!(
                        "{id}: [[firmware]] {:?}: device {d:?} is not one of {}",
                        f.name,
                        crate::devdata::short_list()
                    ));
                }
            }
            firmware.push((f.name.clone(), f.devices.clone()));
        }
        Ok(ServiceTakes {
            id,
            // `[targets]` names the ports of a service; a fixture names them with `ports`
            target_ids: if m.targets.is_empty() {
                m.module.ports.clone()
            } else {
                m.targets.keys().cloned().collect()
            },
            firmware,
            hooks,
        })
    }
}

/// The takes of every module under the repository's module roots at `root`.
pub fn read(root: &Path) -> Result<Vec<ServiceTakes>> {
    let mut out = vec![];
    for dir in crate::module::REPO_MODULE_ROOTS {
        for p in Library::manifest_paths(&root.join(dir)) {
            let text = std::fs::read_to_string(&p).map_err(|e| err!("{}: {e}", p.display()))?;
            out.push(ServiceTakes::parse(&text).map_err(|e| err!("{}: {e}", p.display()))?);
        }
    }
    Ok(out)
}
