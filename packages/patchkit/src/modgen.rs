//! Generator for the typed module sections (`typed.rs`): from the machine records of one module, per module,
//!
//! - `build/gen/gallery.json`: machines with their knobs and parameters, per device, for the gallery.
//! - `build/gen/module_ids.h`: `DK_MACHINE_ID_<ID>` and `DK_FX_ID_<ID>` for the `[[machine]]` and `[[fx]]` ids of `module.toml`: the index
//!   of the entry in its list, which `init` passes to `dk_machine_add` and `dk_fx_add` (docs/plans/sdk.md 6.1).
//!   The machine and effect keys are not here: the packer computes them from the packed name. `DK_KEY_<ID>` is the key of a `[[record]]` id
//!   (`hash24(<module id>:<id>) << 8`), which `init` writes into the record it emits with `dk_record_add`, so the key has one source. `DK_SHORTCUT_<ACTION>` is the
//!   `dk_shortcut_def` of a `[[shortcut]]` (`crate::shortcut_decl`) that `init` passes to `dk_shortcuts_bind`.
//!
//! The output is committed; `patchkit gen --check` fails when a committed file differs from a fresh one. It carries
//! no firmware bytes: only the numbers the module itself declares and the device models.

use crate::error::*;
use crate::module::Library;
use crate::shortcut_decl::{ShortcutDecls, target_devices};
use crate::stock_keys::StockKeys;
use crate::typed::{DevResolved, Knob, Models, RMachine, resolve};

/// One generated file: path relative to the module directory, and its text.
pub type GenFile = (String, String);

/// The permanent type number of a machine (`core/rows` types.toml), if the framework is in the library.
fn type_number(lib: &Library, dev: &str, module: &str, machine: &str) -> Option<i64> {
    let d = lib
        .get("core/rows")?
        .alloc
        .get("machines")?
        .devices
        .get(dev)?;
    let key = format!("{module}:{machine}");
    d.alloc.get(&key).copied()
}

fn gallery(lib: &Library, module: &str, rs: &[DevResolved]) -> Result<String> {
    use serde_json::{Map, Value, json};
    let mut machines: Vec<Value> = vec![];
    let mut ids: Vec<String> = vec![];
    for r in rs {
        for m in &r.machines {
            if !ids.contains(&m.id) {
                ids.push(m.id.clone());
            }
        }
    }
    for id in &ids {
        let mut devs = Map::new();
        let mut first: Option<&RMachine> = None;
        for r in rs {
            let Some(m) = r.machines.iter().find(|m| &m.id == id) else {
                continue;
            };
            first.get_or_insert(m);
            let knobs: Vec<Value> = m
                .knobs
                .iter()
                .enumerate()
                .map(|(j, k)| match k {
                    Knob::Code(0) => Value::Null,
                    Knob::Code(c) => {
                        json!({"slot": r.model.knobs.slot_base + j as i64, "stock": c})
                    }
                    Knob::Param(p) => {
                        json!({"slot": r.model.knobs.slot_base + j as i64, "param": p})
                    }
                })
                .collect();
            let page = r
                .pages
                .iter()
                .find(|p| &p.machine == id)
                .map(|p| json!({"name": p.name, "title": p.title}));
            devs.insert(
                r.dev.clone(),
                json!({
                    "name": m.name, "short": m.short, "type": type_number(lib, &r.dev, module, id),
                    "clone_of": m.clone_of, "position": Value::Null, "own_dsp": m.own_dsp,
                    "level": m.level, "knobs": knobs, "page": page,
                }),
            );
        }
        let m = first.unwrap();
        machines.push(json!({"id": id, "name": m.name, "short": m.short, "devices": devs}));
    }
    let mut params = Map::new();
    for r in rs {
        let list: Vec<Value> = r
            .params
            .iter()
            .map(|p| {
                let mut value = json!({"id": p.id, "name": p.name, "short": p.short, "min": p.min, "max": p.max,
                       "default": p.default, "slot": p.slot, "template": p.template});
                if let Some(word) = p.latched_word {
                    value["latched_word"] = json!(word);
                }
                value
            })
            .collect();
        params.insert(r.dev.clone(), Value::Array(list));
    }
    Ok(serde_json::to_string_pretty(
        &json!({"module": module, "machines": machines, "params": params}),
    )? + "\n")
}

/// `<ID>` of a constant name: the id upper-cased, `-` as `_`.
pub(crate) fn const_suffix(id: &str) -> String {
    id.to_ascii_uppercase().replace('-', "_")
}

/// `build/gen/module_ids.h` of one module, or None when its `module.toml` has no `[[machine]]`, `[[fx]]`, `[[record]]` and `[[shortcut]]`. The machine and effect values are the
/// positions of the ids in the `[[machine]]` and `[[fx]]` lists, which are the rows of the keys table; a record's value is its key, and its service, kind and length follow it.
/// A shortcut's constant is resolved against the keys files `stock` holds, for the devices of the module's ports.
pub fn module_ids(lib: &Library, module: &str, stock: &StockKeys) -> Result<Option<GenFile>> {
    let m = lib
        .get(module)
        .ok_or_else(|| err!("unknown module {module}"))?;
    let man = &m.manifest;
    if man.machines.is_empty()
        && man.fxs.is_empty()
        && man.records.is_empty()
        && man.shortcuts.is_empty()
    {
        return Ok(None);
    }
    let from = match (man.records.is_empty(), man.shortcuts.is_empty()) {
        (true, true) => "[[machine]] and [[fx]]",
        (false, true) => "[[machine]], [[fx]] and [[record]]",
        (true, false) => "[[machine]], [[fx]] and [[shortcut]]",
        (false, false) => "[[machine]], [[fx]], [[record]] and [[shortcut]]",
    };
    let mut t = format!(
        "/* Generated by `patchkit gen` from the {from} ids of module.toml: do not edit. */\n#pragma once\n"
    );
    for (n, r) in man.machines.iter().enumerate() {
        t += &format!("#define DK_MACHINE_ID_{} {n}u\n", const_suffix(&r.id));
    }
    for (n, r) in man.fxs.iter().enumerate() {
        t += &format!("#define DK_FX_ID_{} {n}u\n", const_suffix(&r.id));
    }
    for r in &man.records {
        let key = crate::register::record_key(module, &r.id);
        t += &format!("#define DK_KEY_{} 0x{key:08x}u\n", const_suffix(&r.id));
        // the service, the local kind and the whole length of the record's kind, for `dk_record_add` (the kinds of the SDK's services are also in `dk/gen/records.h`; a test service's are not)
        if let Some((_, service, kind)) = dkheader::KIND_NAMES.iter().find(|k| k.0 == r.kind) {
            let len = dkheader::KINDS
                .iter()
                .find(|k| k.0 == *kind && dkheader::name_hash(k.2) == *service)
                .map_or(0, |k| k.1);
            let id = const_suffix(&r.id);
            t += &format!(
                "#define DK_RECORD_{id}_SERVICE 0x{service:08x}u\n#define DK_RECORD_{id}_KIND {kind}u\n#define DK_RECORD_{id}_LEN {len}u\n"
            );
        }
    }
    let decls = ShortcutDecls::parse(module, &man.shortcuts)?;
    if !decls.is_empty() {
        let devices = target_devices(&man.module.ports);
        t += &ShortcutDecls::header(&decls.resolve(stock, &devices)?);
    }
    Ok(Some(("build/gen/module_ids.h".to_string(), t)))
}

/// The generated files of one module (empty: the module has no typed sections).
pub fn generate(lib: &Library, models: &Models, module: &str) -> Result<Vec<GenFile>> {
    let m = lib
        .get(module)
        .ok_or_else(|| err!("unknown module {module}"))?;
    // a module declares in `init`: `module:check` writes its gallery.json from the emulated device (docs/plans/sdk.md 6.4)
    if !m.manifest.machines.is_empty()
        || !m.manifest.fxs.is_empty()
        || !crate::typed::has_typed(&m.manifest)
    {
        return Ok(vec![]);
    }
    let rs = resolve(&m.manifest, models)?;
    Ok(vec![(
        "build/gen/gallery.json".to_string(),
        gallery(lib, module, &rs)?,
    )])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::module::Module;
    use crate::typed::{MachineDef, PageDef, PageKnob, ParamDef, VoiceDef};

    const HEAD: &str = "[module]\nid = \"machines/t\"\nversion = \"0.1.0\"\nname = \"T\"\ncategory = \"machines\"\ntype = \"machine\"\nauthor = \"digikit\"\nstatus = \"experimental\"\nsummary = \"t.\"\n";

    fn models() -> Models {
        Models::from_texts([
            include_str!("../../../devices/digitakt-ii.toml"),
            include_str!("../../../devices/digitone-ii.toml"),
        ])
        .unwrap()
    }

    fn lib_of(typed: bool) -> (Library, Models) {
        let mut m = Module::from_parts(HEAD, &|_| Err(err!("no files"))).unwrap();
        if typed {
            // a run-time module: its voice needs no DSP object here (a patched-in one gets its state block from that object)
            m.manifest.module.dynamic = true;
            m.manifest.machine = vec![MachineDef {
                id: "t".into(),
                name: "T".into(),
                short: "T".into(),
                stereo: false,
            }];
            m.manifest.param = (0..2)
                .map(|w| ParamDef {
                    id: format!("t_{w}"),
                    machine: "t".into(),
                    word: w,
                    name: "P".into(),
                    short: "P".into(),
                    min: 0,
                    max: 100,
                    default: 50,
                    action: None,
                    glyph: None,
                    latched: false,
                })
                .collect();
            m.manifest.page = vec![PageDef {
                id: "t_p0".into(),
                machine: "t".into(),
                name: "T".into(),
                title: "T".into(),
                knobs: vec![
                    PageKnob {
                        word: 0,
                        position: None,
                    },
                    PageKnob {
                        word: 1,
                        position: None,
                    },
                ],
            }];
            m.manifest.voice = vec![VoiceDef {
                machine: "t".into(),
                render: "_r".into(),
                note_on: "_n".into(),
                desc: "_d".into(),
                stereo: false,
            }];
        }
        let models = models();
        let mut lib = Library { modules: vec![m] };
        lib.lower(&models).unwrap();
        (lib, models)
    }

    #[test]
    fn the_gallery_follows_the_device_models() {
        let (lib, models) = lib_of(true);
        let files = generate(&lib, &models, "machines/t").unwrap();
        assert_eq!(files.len(), 1);
        let g: serde_json::Value = serde_json::from_str(&files[0].1).unwrap();
        assert_eq!(
            g["machines"][0]["devices"]["dt2"]["knobs"][2]["param"],
            "t_1"
        );
        assert_eq!(g["machines"][0]["devices"]["dn2"]["page"]["title"], "T");
        // a parameter's slot is the device's slot base plus its knob position from `param_slots`: words 0 and 1 sit on B and C
        assert_eq!(g["params"]["dn2"][0]["slot"], 26);
        assert_eq!(g["params"]["dn2"][1]["slot"], 27);
        assert_eq!(g["params"]["dt2"][1]["slot"], 2);
    }

    #[test]
    fn module_ids_are_the_positions_in_the_manifest_lists() {
        let toml = format!(
            "{HEAD}\n[[machine]]\nid = \"ana-log\"\n\n[[fx]]\nid = \"fshift\"\n\n[[record]]\nkind = \"lfo_shape\"\nid = \"ramp-up\"\n"
        );
        let m = Module::from_parts(&toml, &|_| Err(err!("no files"))).unwrap();
        let lib = Library { modules: vec![m] };
        let (rel, text) = module_ids(&lib, "machines/t", &StockKeys::embedded())
            .unwrap()
            .unwrap();
        assert_eq!(rel, "build/gen/module_ids.h");
        assert!(text.contains("#define DK_MACHINE_ID_ANA_LOG 0u\n"));
        assert!(text.contains("#define DK_FX_ID_FSHIFT 0u\n"));
        let key = crate::register::record_key("machines/t", "ramp-up");
        assert!(text.contains(&format!("#define DK_KEY_RAMP_UP 0x{key:08x}u\n")));
        assert_eq!(key & 0xff, 0, "the low byte is 0");
        let (lib, _) = lib_of(false);
        assert!(
            module_ids(&lib, "machines/t", &StockKeys::embedded())
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn a_module_without_typed_sections_generates_nothing() {
        let (lib, models) = lib_of(false);
        assert!(generate(&lib, &models, "machines/t").unwrap().is_empty());
    }
}
