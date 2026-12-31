//! The modules a run takes.

use std::path::{Path, PathBuf};

use patchkit_module::module::{Library, LibrarySource, library_with};

use super::stamp;
use crate::{QualityModule, plan::TestPlan};

/// Why the rig cannot load `id`.
fn refusal(library: &Library, id: &str) -> String {
    match library.get(id) {
        None => format!("{id} is not in the module library. Add its folder to PATCHKIT_MODULES."),
        Some(module) => format!(
            "The rig loads machines and effects. {id} is a {:?} module without one.",
            module.manifest.module.kind
        ),
    }
}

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
            None if named => return Err(refusal(&library, &id)),
            None => {}
        }
    }
    Ok(out)
}

/// The stamp of `id` with `plans` now; a result with another one is outdated. `None` without the module.
pub fn source_digest(root: &Path, id: &str, plans: &[TestPlan]) -> Result<Option<String>, String> {
    QualityModule::find(root, id)?
        .map(|module| stamp::of(&module, plans))
        .transpose()
}
