//! The modules the DSP page offers and their target scenarios.
use std::path::Path;

use patchkit_module::module::{LibrarySource, ModuleKind, library_with};
use serde::Serialize;

use dsp_fixture::{TargetScenario, target_scenarios, valid_module_id};

pub(crate) mod baseline;
pub(crate) mod target_fixture;

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct DspQualityModule {
    id: String,
    name: String,
}

#[tauri::command]
pub async fn dsp_quality_modules() -> Result<Vec<DspQualityModule>, String> {
    tauri::async_runtime::spawn_blocking(|| modules(&digi_control::runtime_patch::find_root(None)?))
        .await
        .map_err(|e| e.to_string())?
}

fn modules(root: &Path) -> Result<Vec<DspQualityModule>, String> {
    let library = library_with(root, &LibrarySource::default(), false, Some(&[]))
        .map_err(|e| e.to_string())?;
    let mut choices = Vec::new();
    for module in library.modules {
        let info = module.manifest.module;
        if !matches!(info.kind, ModuleKind::Machine | ModuleKind::Fx)
            || info.category == "test"
            || info.id.starts_with("test/")
            || !valid_module_id(&info.id)
        {
            continue;
        }
        choices.push(DspQualityModule {
            id: info.id,
            name: info.name,
        });
    }
    choices.sort_by_cached_key(|module| (module.name.to_lowercase(), module.id.clone()));
    Ok(choices)
}

#[tauri::command]
pub async fn dsp_target_scenarios(module: String) -> Result<Vec<TargetScenario>, String> {
    if !valid_module_id(&module) {
        return Err("Choose a lowercase module ID in author/name form.".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let root = digi_control::runtime_patch::find_root(None)?;
        let library = library_with(&root, &LibrarySource::default(), false, Some(&[]))
            .map_err(|e| e.to_string())?;
        let Some(module) = library.get(&module) else {
            return Ok(Vec::new());
        };
        target_scenarios(&module.dir.join("tests/target"))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests;
