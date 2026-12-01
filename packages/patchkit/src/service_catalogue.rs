//! The services of the repository as their manifests declare them (`services/<name>/dks/module.toml`): the one source of the record kinds and the pools that the
//! generated code and the catalogue (`catalogue`) carry. Nothing here names a service: a folder with a manifest of `role = "service"` is one.

use crate::error::*;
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
    /// `[module] version`.
    pub version: String,
    pub decl: ServiceDecl,
}

#[derive(Deserialize)]
struct Head {
    module: ModuleHead,
    #[serde(default)]
    service: ServiceDecl,
}

#[derive(Deserialize)]
struct ModuleHead {
    id: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    role: Option<String>,
    #[serde(default)]
    service: Option<String>,
}

/// The service manifest in `text`, read from `path` (for messages): `None` when it is not a service. The declarations are checked
/// (`ServiceDecl::validate`).
pub fn parse(path: &str, text: &str) -> Result<Option<ServiceFile>> {
    let head: Head = toml::from_str(text).map_err(|e| err!("{path}: {e}"))?;
    if head.module.role.as_deref() != Some("service") {
        return Ok(None);
    }
    let Some(service) = head.module.service else {
        return Err(err!(
            "{path}: a module of role \"service\" names its `service`"
        ));
    };
    head.service
        .validate(&head.module.id, &crate::devdata::has_profile_key)?;
    Ok(Some(ServiceFile {
        service,
        path: path.to_string(),
        version: head.module.version,
        decl: head.service,
    }))
}

/// Every service manifest under `root/services/*/dks/`, in folder order.
pub fn read(root: &Path) -> Result<Vec<ServiceFile>> {
    let dir = root.join("services");
    let mut folders: Vec<_> = std::fs::read_dir(&dir)
        .map_err(|e| err!("{}: {e}", dir.display()))?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .collect();
    folders.sort();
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
        if let Some(file) = parse(&rel, &text)? {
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
    Ok(out)
}

#[cfg(test)]
mod tests;
