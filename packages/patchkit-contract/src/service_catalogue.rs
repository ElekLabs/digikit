//! The services of the repository as their manifests declare them (`services/<name>/dks/module.toml`): the one source of the record kinds and the pools that the
//! generated code and the catalogue (`catalogue`) carry. Nothing here names a service: a folder with a manifest of `role = "service"` is one.

use crate::error::*;
use crate::resource::{ImageTable, PlatformTables};
use crate::service_decl::ServiceDecl;
use serde::Deserialize;
use std::path::Path;

/// One service manifest: the service it provides and what it declares (`[[service.record]]`, `[[service.resource]]`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceFile {
    /// The service name (`[module] service`).
    pub service: String,
    /// The manifest, relative to the repository root.
    pub path: String,
    /// `[module] id`: the module project of the service file (its pack target), and its last segment names the packed file.
    pub module: String,
    /// `[module] version`.
    pub version: String,
    /// `[module] callback_order`: the order of the services' callbacks, which is also the order of their generated `[[service]]` rows.
    pub callback_order: u32,
    /// The devices `[targets]` names, by short name.
    pub targets: Vec<String>,
    pub decl: ServiceDecl,
}

#[derive(Deserialize)]
struct Head {
    module: ModuleHead,
    #[serde(default)]
    service: ServiceDecl,
    #[serde(default)]
    targets: std::collections::BTreeMap<String, toml::Value>,
}

#[derive(Deserialize)]
struct ModuleHead {
    id: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    callback_order: u32,
    #[serde(default)]
    role: Option<String>,
    #[serde(default)]
    service: Option<String>,
}

/// The service manifest in `text`, read from `path` (for messages): `None` when it is not a service. The declarations are checked
/// (`ServiceDecl::validate`).
pub fn parse(path: &str, text: &str, tables: &[ImageTable]) -> Result<Option<ServiceFile>> {
    let head: Head = toml::from_str(text).map_err(|e| err!("{path}: {e}"))?;
    if head.module.role.as_deref() != Some("service") {
        return Ok(None);
    }
    let Some(service) = head.module.service else {
        return Err(err!(
            "{path}: a module of role \"service\" names its `service`"
        ));
    };
    head.service.validate(&head.module.id)?;
    let targets: Vec<String> = head
        .targets
        .keys()
        .map(|t| t.split('-').next().unwrap_or(t).to_string())
        .collect();
    head.service
        .check_numbers(&head.module.id, &targets, tables)?;
    Ok(Some(ServiceFile {
        service,
        path: path.to_string(),
        module: head.module.id.clone(),
        version: head.module.version,
        callback_order: head.module.callback_order,
        targets,
        decl: head.service,
    }))
}

/// The runtime devices, by short name.
pub(crate) fn runtime_devices() -> Vec<String> {
    crate::devdata::profile_values()
        .into_iter()
        .map(|(short, _)| short)
        .collect()
}

/// Whether `name` is a number of a runtime device's profile.
pub(crate) fn is_number(name: &str) -> bool {
    crate::devdata::profile_values()
        .iter()
        .any(|(_, keys)| keys.iter().any(|(k, _)| k == name))
}

/// The folders that hold one folder for each service (`<root>/<name>/dks/module.toml`): the services of the runtime and the fixture services of the tests.
pub const ROOTS: [&str; 2] = ["services", "tests/fixtures/services"];

/// Whether the `lib.rs` of a service file takes its hook table from `gen_hooks.rs`: it has the declaration `mod gen_hooks;` (a mention in a comment or a string does not count).
/// `patchkit gen` writes the table for these services, and `service-check` has nothing to compare for them.
pub fn declares_generated_hooks(lib_text: &str) -> bool {
    lib_text.lines().any(|line| {
        let code = line.split("//").next().unwrap_or("").trim();
        let rest = match code.strip_prefix("pub") {
            Some(r) if r.starts_with('(') => r.split_once(')').map_or("", |x| x.1),
            Some(r) => r,
            None => code,
        };
        rest.trim() == "mod gen_hooks;"
    })
}

/// Every service manifest under `root/<ROOTS>/*/dks/`, in folder order. A folder of `ROOTS` that does not exist holds none.
pub fn read(root: &Path) -> Result<Vec<ServiceFile>> {
    let mut folders: Vec<std::path::PathBuf> = vec![];
    for rel in ROOTS {
        let dir = root.join(rel);
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut here: Vec<_> = entries.filter_map(|e| e.ok()).map(|e| e.path()).collect();
        here.sort();
        folders.extend(here);
    }
    let platform = PlatformTables::read(root)?;
    let runtime = runtime_devices();
    let tables = platform.image_tables(&runtime, &is_number)?;
    let mut out: Vec<ServiceFile> = vec![];
    for folder in folders {
        let manifest = folder.join("dks/module.toml");
        let Ok(text) = std::fs::read_to_string(&manifest) else {
            continue;
        };
        let rel = manifest
            .strip_prefix(root)
            .unwrap_or(&manifest)
            .to_string_lossy()
            .into_owned();
        if let Some(file) = parse(&rel, &text, &tables)? {
            if let Some(first) = out.iter().find(|f| f.service == file.service) {
                return Err(err!(
                    "{rel}: the service {} is also provided by {}",
                    file.service,
                    first.path
                ));
            }
            out.push(file);
        }
    }
    distinct_orders(&out)?;
    Ok(out)
}

/// No two services of the runtime hold one `callback_order`: the hash of their names would decide which comes first, and the generated
/// `[[service]]` rows would decide it by the names. A test service is not of the runtime, and a service without a number has none to share.
fn distinct_orders(services: &[ServiceFile]) -> Result<()> {
    let numbered = |f: &&ServiceFile| !f.decl.test && f.callback_order != 0;
    for (i, f) in services.iter().enumerate().filter(|(_, f)| numbered(f)) {
        if let Some(first) = services[..i]
            .iter()
            .filter(numbered)
            .find(|o| o.callback_order == f.callback_order)
        {
            return Err(err!(
                "{}: callback_order {} is taken by {}: see docs/ARCHITECTURE.md \"Callback order\"",
                f.path,
                f.callback_order,
                first.path
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
