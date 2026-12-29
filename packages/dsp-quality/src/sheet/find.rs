//! The modules a run takes.

use std::path::{Path, PathBuf};

use patchkit_module::module::{LibrarySource, library_with};

use crate::QualityModule;

/// The modules named, or every machine and effect under `modules/` and in `PATCHKIT_MODULES`.
pub(super) fn modules(root: &Path, ids: &[String]) -> Result<Vec<QualityModule>, String> {
    let library = library_with(root, &LibrarySource::default(), false, Some(&[]))
        .map_err(|e| e.to_string())?;
    let extra: Vec<PathBuf> = std::env::var_os("PATCHKIT_MODULES")
        .map(|v| std::env::split_paths(&v).collect())
        .unwrap_or_default();
    let mut all: Vec<String> = library
        .modules
        .iter()
        .filter(|m| {
            m.dir.starts_with(root.join("modules")) || extra.iter().any(|e| m.dir.starts_with(e))
        })
        .map(|m| m.manifest.module.id.clone())
        .collect();
    all.sort();
    let named = !ids.is_empty();
    let mut out = Vec::new();
    for id in if named { ids.to_vec() } else { all } {
        match QualityModule::find(root, &id)? {
            Some(module) => out.push(module),
            None if named => return Err(format!("{id} has no machine or effect for the rig.")),
            None => {}
        }
    }
    Ok(out)
}
