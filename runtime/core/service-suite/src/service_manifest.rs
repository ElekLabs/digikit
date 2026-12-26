//! What the suite reads from `dks/module.toml` of a service: the devices of its `[targets]`, its record kinds, its pools and its hooks. The reader is the one that every
//! tool uses (`patchkit_module::module::Module`); this file only picks the facts a host test needs.
use dkrt_abi::platform::DeviceProfile;
use dkrt_abi::profiles::ALL;
use patchkit_contract::service_resource::{Aggregate, Quantity};
use patchkit_module::module::{entry_devices, Module};
use std::path::Path;
use std::string::String;
use std::vec::Vec;

/// Where the capacity of a pool comes from (`limit` of a `[[service.resource]]`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Limit {
    /// A number in the manifest.
    Number(u32),
    /// `"profile:KEY"`: a key of the device's profile.
    Profile(String),
    /// `"table:NAME"`: the rows of a platform table, as the image has it.
    Table(String),
    /// `"init"`: the service gives it at its start.
    Init,
    /// No limit of its own: the pool draws from another.
    None,
}

/// A capacity the service owns (`[[service.resource]]`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pool {
    pub name: String,
    pub limit: Limit,
    /// `aggregate = "max"`: the largest claim counts, times a scale.
    pub max: bool,
    /// `draws_from`: the pool whose limit the units also count against.
    pub draws_from: Option<String>,
}

/// A record kind of the service, with what one record claims.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub kind: u32,
    /// The whole record length, as `[[service.record]] len` gives it.
    pub len: u32,
    /// Units of a pool of the service, by pool name.
    pub claims: Vec<(String, u32)>,
}

/// The facts of one service's manifest.
#[derive(Clone, Debug)]
pub struct ServiceManifest {
    name: String,
    devices: Vec<u32>,
    records: Vec<Record>,
    pools: Vec<Pool>,
    hooks: Vec<String>,
    /// For each hook, the devices it is for (short names, `dt2`); none: every device.
    hook_devices: Vec<Vec<String>>,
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
            // `dn2-1.11` and `dn2-1.12` are one device
            if !devices.contains(&profile.id) {
                devices.push(profile.id);
            }
        }
        if devices.is_empty() {
            return Err("[targets] names no device".into());
        }
        Ok(ServiceManifest {
            name,
            devices,
            records: m
                .service
                .record
                .iter()
                .map(|r| Record {
                    kind: u32::from(r.kind),
                    len: r.len,
                    claims: r.claims.iter().map(|(k, v)| (k.clone(), *v)).collect(),
                })
                .collect(),
            pools: m
                .service
                .resource
                .iter()
                .map(|r| Pool {
                    name: r.name.clone(),
                    limit: match &r.limit {
                        None => Limit::None,
                        Some(Quantity::Number(n)) => {
                            Limit::Number(u32::try_from(*n).unwrap_or(u32::MAX))
                        }
                        Some(Quantity::Text(t)) if t == "init" => Limit::Init,
                        Some(Quantity::Text(t)) => {
                            // a `device:` number is written into the file; the device's profile holds the same value
                            let key = t
                                .strip_prefix("profile:")
                                .or_else(|| t.strip_prefix("device:"));
                            match (key, t.strip_prefix("table:")) {
                                (Some(k), _) => Limit::Profile(k.into()),
                                (_, Some(n)) => Limit::Table(n.into()),
                                _ => Limit::None,
                            }
                        }
                    },
                    max: r.aggregate == Aggregate::Max,
                    draws_from: r.draws_from.clone(),
                })
                .collect(),
            hooks: m.hooks.iter().map(|h| h.name.clone()).collect(),
            hook_devices: m
                .hooks
                .iter()
                .map(|h| {
                    // the one reader of a hook's devices (`devices`, or the devices a `when` capability names)
                    entry_devices(&format!("[[hook]] {:?}", h.name), &h.devices, &h.when)
                        .map_err(|e| e.to_string())
                })
                .collect::<Result<_, _>>()?,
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
    pub fn kinds(&self) -> Vec<(u32, u32)> {
        self.records.iter().map(|r| (r.kind, r.len)).collect()
    }

    /// The record kinds with what one record of each claims.
    pub fn records(&self) -> &[Record] {
        &self.records
    }

    /// The pools (`[[service.resource]]`).
    pub fn pools(&self) -> &[Pool] {
        &self.pools
    }

    /// The names of the hooks the service takes (`[[hook]]`), on any device.
    pub fn hooks(&self) -> &[String] {
        &self.hooks
    }

    /// The names of the hooks that are for `device` (a `DeviceProfile::id`): a hook that declares other devices only is not one of them.
    pub fn hooks_on(&self, device: u32) -> Vec<&str> {
        let short = device_name(device);
        self.hooks
            .iter()
            .zip(&self.hook_devices)
            .filter(|(_, d)| d.is_empty() || d.contains(&short))
            .map(|(h, _)| h.as_str())
            .collect()
    }
}

/// The name of the device with runtime id `id` (`dt2`).
pub fn device_name(id: u32) -> String {
    ALL.iter().find(|p| p.id == id).map_or_else(
        || format!("device {id}"),
        |p| {
            let b = p.name.to_be_bytes();
            String::from_utf8_lossy(&b).trim_end_matches('\0').into()
        },
    )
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
