//! What a test file may ask about a module: for each device of a run, its knobs as the rig reads them.

use std::path::Path;

use serde::Serialize;

use super::find;
use crate::{
    QualityModule,
    control::Control,
    machine::spec::Voice,
    subject::{self, Subject},
};

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Declaration {
    pub(crate) module: String,
    pub(crate) device: String,
    kind: &'static str,
    plays_samples: bool,
    parameters: Vec<Parameter>,
    /// Of a machine.
    #[serde(skip_serializing_if = "Option::is_none")]
    voice: Option<Voice>,
    /// The instructions a block of one voice that a machine's manifest claims for the device.
    #[serde(skip_serializing_if = "Option::is_none")]
    voice_cost: Option<u32>,
    /// The module's folder in the repository at `root`, with `/`: where its test files are. A module from elsewhere has
    /// none.
    #[serde(skip_serializing_if = "Option::is_none")]
    folder: Option<String>,
    /// Why the module could not be declared: it has no knobs here.
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Parameter {
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    short: Option<String>,
    min: f64,
    max: f64,
    default: f64,
    stepped: bool,
    pitch: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    stock_tune: bool,
}

/// The devices that a run of `module` takes.
pub(super) fn devices(module: &QualityModule, quick: bool) -> &[String] {
    let all = module.devices();
    &all[..if quick { all.len().min(1) } else { all.len() }]
}

/// What `loaded` says of a module's knobs; why it says nothing, when it did not load.
fn described(
    module: &str,
    device: &str,
    machine: bool,
    folder: Option<String>,
    loaded: Result<Box<dyn Subject>, String>,
) -> Declaration {
    let (subject, error) = match loaded {
        Ok(subject) => (Some(subject), None),
        Err(error) => (None, Some(error)),
    };
    Declaration {
        module: module.into(),
        device: device.into(),
        kind: if machine { "machine" } else { "effect" },
        plays_samples: subject
            .as_ref()
            .is_some_and(|subject| subject.plays_samples()),
        parameters: subject
            .iter()
            .flat_map(|subject| subject.knobs())
            .map(|knob| Parameter {
                name: knob.name.clone(),
                short: knob.short.clone(),
                min: knob.lo / knob.unit,
                max: knob.hi / knob.unit,
                default: knob.default / knob.unit,
                stepped: knob.stepped,
                pitch: knob.pitch(),
                stock_tune: knob.stock_tune,
            })
            .collect(),
        voice: subject.as_ref().and_then(|subject| subject.voice()),
        voice_cost: subject.as_ref().and_then(|subject| subject.voice_cost()),
        folder,
        error,
    }
}

fn declaration(root: &Path, module: &QualityModule, device: &str) -> Declaration {
    let folder = module.dir().strip_prefix(root).ok().map(|folder| {
        let parts: Vec<_> = folder.iter().map(|part| part.to_string_lossy()).collect();
        parts.join("/")
    });
    described(
        module.id(),
        device,
        module.is_machine(),
        folder,
        subject::load(module, device),
    )
}

/// The declarations of the modules of a run over `ids` (all machines and effects when empty). A module that does not load
/// is declared with why; only a cancel or a module that is not there is an error.
pub fn declare(
    root: &Path,
    ids: &[String],
    quick: bool,
    control: &Control,
) -> Result<Vec<Declaration>, String> {
    let mut declared = Vec::new();
    for module in find::modules(root, ids)? {
        for device in devices(&module, quick) {
            control.check()?;
            declared.push(declaration(root, &module, device));
        }
    }
    control.check()?;
    Ok(declared)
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
            stock_tune: false,
        }],
        voice: None,
        voice_cost: None,
        folder: None,
        error: None,
    }
}
