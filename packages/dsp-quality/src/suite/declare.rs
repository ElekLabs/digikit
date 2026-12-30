//! What a test file may ask about a module: for each device of a run, its knobs as the rig reads them.

use std::path::Path;

use serde::Serialize;

use super::find;
use crate::{QualityModule, subject};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Declaration {
    pub(crate) module: String,
    pub(crate) device: String,
    kind: &'static str,
    plays_samples: bool,
    parameters: Vec<Parameter>,
    /// The module's folder in the repository at `root`, with `/`: where its test files are. A module from elsewhere has
    /// none.
    #[serde(skip_serializing_if = "Option::is_none")]
    folder: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
struct Parameter {
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    short: Option<String>,
    min: f64,
    max: f64,
    default: f64,
    stepped: bool,
    pitch: bool,
}

/// The devices that a run of `module` takes.
pub(super) fn devices(module: &QualityModule, quick: bool) -> &[String] {
    let all = module.devices();
    &all[..if quick { all.len().min(1) } else { all.len() }]
}

fn declaration(root: &Path, module: &QualityModule, device: &str) -> Declaration {
    // a module that does not load has no knobs here; the run says why
    let loaded = subject::load(module, device).ok();
    Declaration {
        module: module.id().into(),
        device: device.into(),
        kind: if module.is_machine() {
            "machine"
        } else {
            "effect"
        },
        plays_samples: loaded
            .as_ref()
            .is_some_and(|subject| subject.plays_samples()),
        parameters: loaded
            .iter()
            .flat_map(|subject| subject.knobs())
            .map(|knob| Parameter {
                name: knob.name.clone(),
                short: knob.short.clone(),
                min: knob.lo,
                max: knob.hi,
                default: knob.default,
                stepped: knob.stepped,
                pitch: knob.pitch(),
            })
            .collect(),
        folder: module.dir().strip_prefix(root).ok().map(|folder| {
            let parts: Vec<_> = folder.iter().map(|part| part.to_string_lossy()).collect();
            parts.join("/")
        }),
    }
}

/// The declarations of the modules of a run over `ids` (all machines and effects when empty).
pub fn declare(root: &Path, ids: &[String], quick: bool) -> Result<Vec<Declaration>, String> {
    let found = find::modules(root, ids)?;
    Ok(found
        .iter()
        .flat_map(|module| {
            devices(module, quick)
                .iter()
                .map(|device| declaration(root, module, device))
        })
        .collect())
}

/// A declaration of no module: one knob that moves and does not step. Its plan holds the course and the bounds that a
/// recording of a stock sound is judged with.
pub fn stock() -> Declaration {
    Declaration {
        module: "stock".into(),
        device: "stock".into(),
        kind: "effect",
        plays_samples: false,
        parameters: vec![Parameter {
            name: "stock".into(),
            short: None,
            min: 0.0,
            max: 1.0,
            default: 0.0,
            stepped: false,
            pitch: false,
        }],
        folder: None,
    }
}
