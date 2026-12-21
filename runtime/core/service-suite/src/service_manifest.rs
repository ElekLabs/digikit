//! What the suite reads from `dks/module.toml` of a service: the devices of its `[targets]`, its record kinds, its pools and its hooks. The reader is the one that every
//! tool uses (`patchkit_module::module::Module`); this file only picks the facts a host test needs.
use dkrt_abi::platform::DeviceProfile;
use dkrt_abi::profiles::ALL;
use patchkit_contract::service_resource::Quantity;
use patchkit_module::module::Module;
use std::path::Path;
use std::string::String;
use std::vec::Vec;

/// A capacity the service owns (`[[service.resource]]`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pool {
    pub name: String,
    /// The platform table the capacity is (`limit = "table:NAME"`): the one kind of pool a host test can read, as the table's rows in use. `None` for a number, a profile key or `init`.
    pub table: Option<String>,
}

/// The facts of one service's manifest.
#[derive(Clone, Debug)]
pub struct ServiceManifest {
    name: String,
    devices: Vec<u32>,
    kinds: Vec<(u32, u32)>,
    pools: Vec<Pool>,
    hooks: Vec<String>,
}

impl ServiceManifest {
    /// Read the manifest of the service crate in `crate_dir` (`DIR/dks/module.toml`).
    pub fn read(crate_dir: &Path) -> Result<ServiceManifest, String> {
        let path = crate_dir.join("dks/module.toml");
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        ServiceManifest::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// The facts of the manifest `text`.
    pub fn parse(text: &str) -> Result<ServiceManifest, String> {
        // the objects the manifest names are built files: a host test needs none of them
        let module = Module::from_parts_lenient(text, &|p| Err(patchkit_module_error(p)))
            .map_err(|e| e.to_string())?;
        let m = &module.manifest;
        let name = m
            .module
            .service
            .clone()
            .ok_or("[module] has no `service`: not a service manifest")?;
        let mut devices = Vec::new();
        for target in m.targets.keys() {
            let short = target.split('-').next().unwrap_or(target);
            let profile = profile_named(short)
                .ok_or_else(|| format!("[targets] `{target}`: no device profile `{short}`"))?;
            devices.push(profile.id);
        }
        if devices.is_empty() {
            return Err("[targets] names no device".into());
        }
        Ok(ServiceManifest {
            name,
            devices,
            kinds: m
                .service
                .record
                .iter()
                .map(|r| (u32::from(r.kind), r.len))
                .collect(),
            pools: m
                .service
                .resource
                .iter()
                .map(|r| Pool {
                    name: r.name.clone(),
                    table: match &r.limit {
                        Some(Quantity::Text(t)) => t.strip_prefix("table:").map(String::from),
                        _ => None,
                    },
                })
                .collect(),
            hooks: m.hooks.iter().map(|h| h.name.clone()).collect(),
        })
    }

    /// The service's name (`[module] service`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The device ids of the profiles `[targets]` names (`DeviceProfile::id`), in file order.
    pub fn devices(&self) -> &[u32] {
        &self.devices
    }

    /// The record kinds, (kind, whole record length), as `[[service.record]]` gives them.
    pub fn kinds(&self) -> &[(u32, u32)] {
        &self.kinds
    }

    /// The pools (`[[service.resource]]`).
    pub fn pools(&self) -> &[Pool] {
        &self.pools
    }

    /// The names of the hooks the service takes (`[[hook]]`).
    pub fn hooks(&self) -> &[String] {
        &self.hooks
    }
}

/// The profile of the device file named `short` (`dt2`, `dn2`, `st`): its `name` word is the name in big-endian bytes.
fn profile_named(short: &str) -> Option<&'static DeviceProfile> {
    let mut word = [0u8; 4];
    word.get_mut(..short.len())?
        .copy_from_slice(short.as_bytes());
    ALL.iter().find(|p| p.name == u32::from_be_bytes(word))
}

fn patchkit_module_error(path: &str) -> patchkit_firmware::error::Error {
    patchkit_firmware::error::Error(format!("{path}: a host test reads no built object"))
}

#[cfg(test)]
mod tests;
