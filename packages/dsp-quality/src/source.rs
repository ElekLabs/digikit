use std::{
    fs,
    path::{Path, PathBuf},
};

use device_profile::{DeviceProfile, Registry};
use patchkit_module::module::{LibrarySource, ModuleKind, library_with};
use serde::Deserialize;
use sharc_native::GenCore;
use sharc_peer::dsp_core::core_for_device;

#[derive(Deserialize)]
struct Builds {
    object: Vec<Object>,
}

#[derive(Deserialize)]
struct Object {
    place: String,
    #[serde(default)]
    sources: Vec<PathBuf>,
    #[serde(default)]
    devices: Vec<String>,
}

#[derive(Deserialize)]
struct Gallery {
    #[serde(default)]
    effects: Vec<GalleryEffect>,
}

#[derive(Deserialize)]
struct GalleryEffect {
    #[serde(default)]
    knobs: Vec<KnobRange>,
}

#[derive(Deserialize)]
pub(crate) struct KnobRange {
    #[serde(default)]
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) short: String,
    pub(crate) min: f32,
    pub(crate) max: f32,
    #[serde(default)]
    pub(crate) default: f32,
    /// Declared `DK_PARAM_STEPPED`.
    #[serde(default)]
    pub(crate) stepped: bool,
}

/// A source module that the SHARC rig can load.
pub struct QualityModule {
    root: PathBuf,
    dir: PathBuf,
    id: String,
    name: String,
    version: String,
    kind: ModuleKind,
    prefix: String,
    devices: Vec<String>,
    objects: Builds,
}

impl QualityModule {
    /// The module in the library; `None` when it is not one that the rig loads.
    pub fn find(root: &Path, id: &str) -> Result<Option<Self>, String> {
        let library = library_with(root, &LibrarySource::default(), false, Some(&[]))
            .map_err(|e| e.to_string())?;
        let Some(module) = library.get(id) else {
            return Ok(None);
        };
        let kind = module.manifest.module.kind;
        let prefix = match kind {
            ModuleKind::Fx => match module.manifest.fxs.first() {
                Some(fx) => fx.dsp_prefix().0,
                None => return Ok(None),
            },
            ModuleKind::Machine if !module.manifest.machines.is_empty() => String::new(),
            _ => return Ok(None),
        };
        let registry = Registry::load().map_err(|e| e.to_string())?;
        let devices = rig_profiles(&registry)
            .filter(|profile| module.manifest.module.builds_for(&profile.short))
            .map(|profile| profile.short.clone())
            .collect();
        let manifest = module.dir.join("module.toml");
        let objects = toml::from_str(&read(&manifest)?)
            .map_err(|e| format!("{}: {e}", manifest.display()))?;
        Ok(Some(Self {
            root: root.to_path_buf(),
            dir: module.dir.clone(),
            id: id.into(),
            name: module.manifest.module.name.clone(),
            version: module.manifest.module.version.clone(),
            kind,
            prefix,
            devices,
            objects,
        }))
    }

    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    pub(crate) fn dir(&self) -> &Path {
        &self.dir
    }

    pub(crate) fn id(&self) -> &str {
        &self.id
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn version(&self) -> &str {
        &self.version
    }

    pub(crate) fn is_machine(&self) -> bool {
        self.kind == ModuleKind::Machine
    }

    pub(crate) fn devices(&self) -> &[String] {
        &self.devices
    }

    pub(crate) fn process(&self) -> String {
        format!("_{}_process", self.prefix)
    }
    pub(crate) fn desc(&self) -> String {
        format!("_{}_desc", self.prefix)
    }

    pub(crate) fn knob_ranges(&self) -> Result<Vec<[f32; 2]>, String> {
        Ok(self
            .knobs()?
            .into_iter()
            .map(|knob| [knob.min, knob.max])
            .collect())
    }

    /// Bit `j` for each knob `j` that is declared `DK_PARAM_STEPPED`.
    pub(crate) fn stepped_mask(&self) -> Result<u8, String> {
        Ok(crate::fx::stepped_mask(
            self.knobs()?.iter().map(|knob| knob.stepped),
        ))
    }

    pub(crate) fn knobs(&self) -> Result<Vec<KnobRange>, String> {
        let path = self.dir.join("build/gen/gallery.json");
        let built = read(&path).map_err(|e| {
            format!(
                "{} is not built (module:pack makes its knob table). {e}",
                self.id
            )
        })?;
        let gallery: Gallery =
            serde_json::from_str(&built).map_err(|e| format!("{}: {e}", path.display()))?;
        let Some(effect) = gallery.effects.into_iter().next() else {
            return Ok(Vec::new());
        };
        if effect
            .knobs
            .iter()
            .any(|knob| !knob.min.is_finite() || !knob.max.is_finite() || !knob.default.is_finite())
        {
            return Err(format!("{}: FX knob ranges must be finite", path.display()));
        }
        Ok(effect.knobs)
    }

    pub(crate) fn sources(&self, device: &str) -> Result<Vec<PathBuf>, String> {
        let mut sources = Vec::new();
        for object in &self.objects.object {
            if !object.place.starts_with("dsp.")
                || (!object.devices.is_empty() && !object.devices.iter().any(|d| d == device))
            {
                continue;
            }
            for path in &object.sources {
                let full = self.dir.join(path);
                if path.extension().is_some_and(|ext| ext == "s") && !sources.contains(&full) {
                    sources.push(full);
                }
            }
        }
        if sources.is_empty() {
            return Err(format!(
                "{} has no DSP assembly sources for {device}.",
                self.id
            ));
        }
        Ok(sources)
    }
}

fn rig_profiles(registry: &Registry) -> impl Iterator<Item = &DeviceProfile> {
    registry.devices().iter().filter(|profile| {
        profile.acceptance.as_ref().is_some_and(|acceptance| {
            registry
                .dsp_for(&profile.short, &acceptance.firmware)
                .is_some()
        })
    })
}

pub(crate) fn core(device: &str) -> Result<&'static GenCore, String> {
    let registry = Registry::load().map_err(|e| e.to_string())?;
    let firmware = registry
        .devices()
        .iter()
        .find(|profile| profile.short == device)
        .and_then(|profile| profile.acceptance.as_ref())
        .ok_or_else(|| format!("No acceptance firmware is configured for {device}."))?;
    let dsp = registry
        .dsp_for(device, &firmware.firmware)
        .ok_or_else(|| format!("No DSP profile for {device} {}.", firmware.firmware))?;
    core_for_device(device, &dsp.image)
}

pub(crate) fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}
