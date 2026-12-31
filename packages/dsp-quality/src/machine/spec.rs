//! Authored machine entry points, generated knob declarations and the DSP frame layout.

mod frame;

use crate::source::read;
use patchkit_module::module::{AllocTable, EntryDef, IdRef, ModuleInfo, ModuleKind, UsesByDevice};
use serde::Deserialize;
pub(crate) use self::frame::{Frame, Place};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Layout {
    Track,
    Slot,
}

/// How a machine's voice is played.
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub(crate) struct Voice {
    pub(crate) channels: u32,
    /// Blocks that the voice puts out before the first block of a note.
    pub(crate) delay: u32,
}

impl Layout {
    pub(crate) fn voice(self) -> Voice {
        Voice {
            channels: self.channels(),
            delay: self.delay() as u32,
        }
    }

    /// A track has a voice for each channel; a slot has one.
    pub(crate) fn channels(self) -> u32 {
        match self {
            Self::Track => 2,
            Self::Slot => 1,
        }
    }

    /// The voice of a slot puts out its block in the call after the one that made it.
    pub(crate) fn delay(self) -> usize {
        match self {
            Self::Track => 0,
            Self::Slot => 1,
        }
    }

    /// A track voice has a record word that says whether it sounds.
    pub(crate) fn has_record(self) -> bool {
        self == Self::Track
    }
}

pub(crate) struct Param {
    pub(crate) id: String,
    pub(crate) place: Place,
    pub(crate) lo: u32,
    pub(crate) hi: u32,
    pub(crate) default: u32,
    pub(crate) stock: bool,
    /// Of a parameter on the stock TUNE knob: the voice reads this knob, which holds the neutral word, and the stock
    /// tune is folded into the note.
    pub(crate) voice_knob: Option<u32>,
    pub(crate) latched_word: Option<u32>,
}

impl Param {
    pub(crate) fn mid(&self) -> u32 {
        u32::midpoint(self.lo, self.hi) & !0xff
    }
}

pub(crate) struct MachineSpec {
    pub(crate) module: String,
    pub(crate) device: String,
    pub(crate) dir: PathBuf,
    pub(crate) layout: Layout,
    pub(crate) sources: Vec<PathBuf>,
    pub(crate) entry: String,
    pub(crate) machine_type: u32,
    pub(crate) params: Vec<Param>,
    pub(crate) frame: Frame,
    pub(crate) note_on: Option<String>,
    pub(crate) desc: Option<String>,
    pub(crate) fixtures: Vec<String>,
    pub(crate) sample_records: Option<String>,
    /// The data symbol of the control sets of the sample pool.
    pub(crate) sample_control: Option<String>,
    /// `machines.voice_cost` of the manifest for this device: the instructions a block of one voice that it claims.
    pub(crate) voice_cost: Option<u32>,
}

#[derive(Deserialize)]
struct Manifest {
    module: ModuleInfo,
    #[serde(default)]
    machine: Vec<IdRef>,
    #[serde(default)]
    entry: Vec<EntryDef>,
    #[serde(default)]
    object: Vec<Object>,
    #[serde(default)]
    targets: HashMap<String, String>,
    #[serde(default)]
    uses: UsesByDevice,
    #[serde(default)]
    conformance: Conformance,
}

#[derive(Deserialize)]
struct Object {
    devices: Option<Vec<String>>,
    #[serde(default)]
    sources: Vec<PathBuf>,
}

#[derive(Default, Deserialize)]
struct Conformance {
    #[serde(default)]
    fixtures: Vec<String>,
    sample_records: Option<String>,
    sample_control: Option<String>,
}

#[derive(Deserialize)]
struct Gallery {
    #[serde(default)]
    machines: Vec<GalleryMachine>,
    #[serde(default)]
    params: HashMap<String, Vec<GalleryParam>>,
}

#[derive(Deserialize)]
struct GalleryMachine {
    id: String,
    #[serde(default)]
    devices: HashMap<String, GalleryDevice>,
}

#[derive(Deserialize)]
struct GalleryDevice {
    #[serde(default)]
    knobs: Vec<Option<GalleryKnob>>,
}

#[derive(Deserialize)]
struct GalleryKnob {
    param: Option<String>,
    stock: Option<u32>,
}

#[derive(Deserialize)]
struct GalleryParam {
    id: String,
    min: u32,
    max: u32,
    default: u32,
    latched_word: Option<u32>,
    /// Where the value is kept: 0x80000000 and up names a word of the track's sound, not a knob.
    slot: Option<u32>,
}

#[derive(Deserialize)]
struct DeviceDoc {
    device: Option<DeviceId>,
    adapter: Option<Adapter>,
    modules: Option<Modules>,
}

#[derive(Deserialize)]
struct DeviceId {
    short: String,
}

#[derive(Deserialize)]
struct Adapter {
    machine: Option<MachineAdapter>,
}

#[derive(Deserialize)]
struct MachineAdapter {
    voice_unit: Layout,
    tune_slot: Option<u32>,
    /// The knob position of parameter n of a machine.
    #[serde(default)]
    param_slots: Vec<u32>,
}

#[derive(Deserialize)]
struct Modules {
    frame: Option<Frame>,
}

impl MachineSpec {
    /// Return no spec when this module has no machine DSP for the selected device.
    pub(crate) fn load(
        root: &Path,
        dir: &Path,
        module: &str,
        device: &str,
    ) -> Result<Option<Self>, String> {
        if module.starts_with("core/") {
            return Ok(None);
        }
        let dir = root.join(dir);
        let path = dir.join("module.toml");
        let manifest: Manifest = toml::from_str(&read(&path)?)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let (base, which) = module
            .split_once('#')
            .map_or((module, None), |(base, which)| (base, Some(which)));
        let machine_index = which.map_or(Ok(0), |id| {
            manifest
                .machine
                .iter()
                .position(|machine| machine.id == id)
                .ok_or_else(|| format!("{module}: the module declares no machine {id}"))
        })?;
        if !manifest.module.builds_for(device) {
            return Ok(None);
        }
        let machine = manifest
            .machine
            .get(machine_index)
            .filter(|_| manifest.module.kind == ModuleKind::Machine);
        let (entry, note_on, desc, literal, machine_id) = if let Some(machine) = machine {
            let (prefix, _) = machine.dsp_prefix();
            (
                format!("_{prefix}_render"),
                Some(format!("_{prefix}_note_on")),
                Some(format!("_{prefix}_desc")),
                None,
                Some(machine.id.as_str()),
            )
        } else if let Some((entry, pc)) = manifest.entry.iter().find_map(|entry| {
            (entry.registry == "voices")
                .then(|| entry.fields.get("pc")?.as_str().map(|pc| (entry, pc)))
                .flatten()
        }) {
            (pc.to_owned(), None, None, entry.fields.get("type"), None)
        } else {
            return Ok(None);
        };
        let sources = manifest
            .object
            .iter()
            .filter(|object| {
                object
                    .devices
                    .as_ref()
                    .is_none_or(|devices| devices.iter().any(|id| id == device))
            })
            .flat_map(|object| &object.sources)
            .filter(|source| {
                source.extension().is_some_and(|ext| ext == "s")
                    && source.iter().any(|component| component == "dsp")
            })
            .map(|source| dir.join(source))
            .collect::<Vec<_>>();
        if sources.is_empty() {
            return Ok(None);
        }

        let (adapter, frame) = device_layout(root, device)?;
        let layout = adapter.voice_unit;
        let machine_type = machine_type(root, base, device, &manifest, machine_id, literal)?;
        let params = machine_params(&dir, module, device, &manifest, machine_index, &adapter)?;
        let cost = manifest.uses.for_device(device).dsp_cost_voice;
        let voice_cost = (cost != 0).then_some(cost);
        Ok(Some(Self {
            module: module.into(),
            device: device.into(),
            dir,
            layout,
            sources,
            entry,
            machine_type,
            params,
            frame,
            note_on,
            desc,
            fixtures: manifest.conformance.fixtures,
            sample_records: manifest.conformance.sample_records,
            sample_control: manifest.conformance.sample_control,
            voice_cost,
        }))
    }
}

fn machine_type(
    root: &Path,
    module: &str,
    device: &str,
    manifest: &Manifest,
    machine: Option<&str>,
    literal: Option<&toml::Value>,
) -> Result<u32, String> {
    if let Some(value) = literal.and_then(toml::Value::as_integer) {
        return u32::try_from(value).map_err(|_| format!("{module}: invalid machine type {value}"));
    }
    let literal = literal.and_then(toml::Value::as_str);
    if let Some(text) = literal {
        let (digits, radix) = text
            .strip_prefix("0x")
            .map_or((text, 10), |digits| (digits, 16));
        if let Ok(number) = u32::from_str_radix(digits, radix) {
            return Ok(number);
        }
    }
    let id = literal
        .and_then(|entry| entry.split('.').nth(1))
        .or(machine)
        .unwrap_or("undefined");
    let key = format!("{module}:{id}");
    let path = root.join("runtime/platform/rows/types.toml");
    let table =
        AllocTable::parse(&read(&path)?).map_err(|error| format!("{}: {error}", path.display()))?;
    let found = table.devices.get(device).and_then(|types| {
        types
            .alloc
            .get(&key)
            .copied()
            .or(types.dynamic_first.filter(|_| manifest.module.dynamic))
    });
    found
        .and_then(|number| u32::try_from(number).ok())
        .ok_or_else(|| {
            format!(
                "{module}: no machine type for {key} in {} [{device}]",
                path.display()
            )
        })
}

fn machine_params(
    dir: &Path,
    module: &str,
    device: &str,
    manifest: &Manifest,
    index: usize,
    adapter: &MachineAdapter,
) -> Result<Vec<Param>, String> {
    let path = dir.join("build/gen/gallery.json");
    let gallery: Gallery = serde_json::from_str(&read(&path)?)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    let params = gallery
        .params
        .get(device)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let wanted = manifest
        .targets
        .keys()
        .chain(&manifest.module.ports)
        .any(|port| port.split('-').next() == Some(device))
        || manifest.object.iter().any(|object| {
            object
                .devices
                .as_ref()
                .is_some_and(|ids| ids.iter().any(|id| id == device))
        });
    if !manifest.machine.is_empty() && wanted {
        for machine in &gallery.machines {
            let problem = if !machine.devices.contains_key(device) {
                Some("is not listed")
            } else if params.is_empty() && manifest.uses.for_device(device).param_rows != 0 {
                Some("has no parameter")
            } else {
                None
            };
            if let Some(problem) = problem {
                return Err(format!(
                    "{module}: {device}: machine {} {problem} in {}; run `mise run module:check {module}`",
                    machine.id,
                    path.display()
                ));
            }
        }
    }
    let mut out: Vec<Param> = gallery
        .machines
        .get(index)
        .and_then(|machine| machine.devices.get(device))
        .into_iter()
        .flat_map(|machine| machine.knobs.iter().enumerate())
        .filter_map(|(knob, value)| {
            let value = value.as_ref()?;
            let knob = knob as u32;
            let declared = value.param.as_ref().and_then(|id| {
                // Match the generated knob list by id. Its array position is the DSP knob index.
                params.iter().rev().find(|p| p.id == *id)
            });
            if let Some(p) = declared {
                // a knob of the module is at the tune slot only when the machines service put it there: its role is
                // TUNE, and the voice gets its pitch from the stock TUNE
                let on_tune = adapter.tune_slot == Some(knob);
                Some(Param {
                    voice_knob: on_tune
                        .then(|| {
                            let nth = params.iter().position(|other| other.id == p.id)?;
                            adapter.param_slots.get(nth).copied()
                        })
                        .flatten(),
                    id: p.id.clone(),
                    place: Place::Knob(knob),
                    lo: p.min,
                    hi: p.max,
                    default: p.default,
                    stock: false,
                    latched_word: p.latched_word,
                })
            } else if value.stock == Some(0xca) {
                // The stock SAMPLE tune row consumed by the rig.
                Some(Param {
                    id: "tune".into(),
                    place: Place::Knob(knob),
                    lo: 0,
                    hi: 0x7f00,
                    default: 0x4000,
                    stock: true,
                    voice_knob: None,
                    latched_word: None,
                })
            } else {
                None
            }
        })
        .collect();
    add_word_params(&mut out, params);
    Ok(out)
}

/// A parameter on a word of the sound has no knob (the machines service's `NativeSlot`). The voice reads the words in
/// the order of the declaration, so a machine that has one takes that order for all, after the stock rows.
fn add_word_params(out: &mut Vec<Param>, params: &[GalleryParam]) {
    let words = params.iter().filter_map(|p| {
        let slot = p.slot.filter(|&slot| slot >= 0x8000_0000)?;
        Some(Param {
            id: p.id.clone(),
            place: Place::Word(slot & 0xff),
            lo: p.min,
            hi: p.max,
            default: p.default,
            stock: false,
            voice_knob: None,
            latched_word: None,
        })
    });
    let count = out.len();
    out.extend(words);
    if out.len() > count {
        out.sort_by_key(|p| (!p.stock).then(|| params.iter().position(|d| d.id == p.id)));
    }
}

fn device_layout(root: &Path, device: &str) -> Result<(MachineAdapter, Frame), String> {
    let dir = root.join("devices");
    let paths = fs::read_dir(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    for path in paths {
        let path = path.map_err(|error| error.to_string())?.path();
        if path.extension().is_none_or(|ext| ext != "toml") || !path.is_file() {
            continue;
        }
        let doc: DeviceDoc = toml::from_str(&read(&path)?)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        if !doc.device.is_some_and(|id| id.short == device) {
            continue;
        }
        let layout = doc.adapter.and_then(|adapter| adapter.machine);
        let frame = doc.modules.and_then(|modules| modules.frame);
        return match (layout, frame) {
            (Some(adapter), Some(frame)) => Ok((adapter, frame)),
            _ => Err(format!("{}: missing SHARC machine layout", path.display())),
        };
    }
    Err(format!("no device file for {device}"))
}

impl MachineSpec {
    /// The parameter word of a knob value as a test file writes it, where 64 is the middle.
    pub(crate) fn word(&self, value: f32) -> u32 {
        (f64::from(value) * 256.0).round() as u32
    }
}

#[cfg(test)]
mod tests;
