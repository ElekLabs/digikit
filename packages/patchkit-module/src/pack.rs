//! Pack one run-time module as a .dkm: the build of its stale objects, the CF object, and for a run-time (dynamic) module its DSP sections for one device. The CLI `pack` and the desktop app's module library call it.

use crate::error::*;
use crate::module::{Library, Module, ModuleKind};
use crate::peer_voice;
use patchkit_object::interrupt::Interrupt;

/// What `pack_module` takes besides the library and the module id.
#[derive(Debug, Default, Clone)]
pub struct PackOptions {
    /// `--device`: required for a run-time (dynamic) module.
    pub device: Option<String>,
    /// `--name`: the name in the .dkm (default: the module id).
    pub name: Option<String>,
    /// `--trace`: sets the trace bit.
    pub trace: bool,
    /// The committed ports (the registry loaded from the repository's `ports/` folder, or built from the bundle's port texts in the browser): a service whose hooks are not all
    /// `optional` is packed only when each hook has its site on every port of the devices it is for (`ServiceTakes::missing_on_ports`), so the loader never meets a required hook
    /// that its firmware lacks. A service with such a hook and no ports is refused; `Err` carries why the ports could not be read.
    pub ports: Option<std::result::Result<crate::port::Registry, String>>,
    /// `--write-ids`: the caller writes the module's id list anew after the pack, so the pack does not hold the committed one against the tables.
    pub write_ids: bool,
    /// What the module's Workbench declaration adds, for a module that has no folder to read it from (a package in memory: `wasm::workbench_files`).
    pub workbench: Option<WorkbenchPart>,
    /// The `module.toml` texts of modules that are not in the library but that the module may `requires` (the browser packs from a library of the one module and reads the
    /// firmware's platform modules from the repository's side of the build). See `platform_needs::KnownModules`.
    pub known_manifests: Vec<String>,
}

/// The parts of a Workbench declaration that a pack needs besides the compiled objects: the runtime it asks for and its descriptor bytes.
#[derive(Debug, Default, Clone, serde::Deserialize)]
pub struct WorkbenchPart {
    #[serde(default)]
    pub runtime_floor: u32,
    #[serde(default)]
    pub descriptor: Option<Vec<u8>>,
}

impl PackOptions {
    /// `device`, with the committed ports of the repository at `root` for the hook check.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn for_device(root: &std::path::Path, device: &str) -> PackOptions {
        PackOptions {
            device: Some(device.into()),
            ports: Some(crate::port::Registry::from_dir(&root.join("ports")).map_err(|e| e.0)),
            ..Default::default()
        }
    }
}

/// Refuse a service with a take (a required hook, a patch site, a `[[firmware]]` name, or a `cf.*` name its object uses: `used`) that a port of a device it is for lacks, or
/// whose ports cannot be read. The same rule as `patchkit-tools service-check` and the port builder (`ServiceTakes::missing_on_ports`), at the one place every service file
/// passes: `service-check` reads the manifest, the port builder the names `ports/fw` lists, and the packer the names the object really uses (so a service outside the
/// repository is covered). Without ports to check against a service with a take or a used name is refused, never packed unchecked.
fn check_takes(
    takes: &crate::service_takes::ServiceTakes,
    used: &[String],
    ports: Option<&std::result::Result<crate::port::Registry, String>>,
) -> Result<()> {
    let id = &takes.id;
    if !takes.needs_ports() && used.is_empty() {
        return Ok(());
    }
    let Some(ports) = ports else {
        return Err(err!(
            "{id}: the service has a hook, patch or firmware name that is not `optional`, or its object uses a `cf.*` name, and no ports/ folder was given to check that every firmware has it"
        ));
    };
    let reg = ports
        .as_ref()
        .map_err(|e| err!("{id}: the hook sites cannot be checked: {e}"))?;
    let lines = takes.missing_on_ports(reg, used.iter().map(String::as_str));
    if !lines.is_empty() {
        return Err(err!("{}", lines.join("; ")));
    }
    Ok(())
}

/// A packed module.
pub struct Packed {
    /// The .dkm file.
    pub bytes: Vec<u8>,
    /// The same file, parsed.
    pub dkm: crate::dkm::Dkm,
    name: String,
    cf: Option<crate::dko::Dko>,
    /// The compiler's names of `cf` when it is a canonical (Rust) object.
    cf_names: Option<crate::dko::Names>,
    /// The hash of the sources of the ColdFire object (its provenance sidecar); None for a module with no sidecar (built from parts, in a browser).
    cf_source_sha256: Option<String>,
    dsp: Option<crate::dko::Dko>,
}

impl Packed {
    /// The address map of the code the loader places: ColdFire symbols, and for a module with a DSP object its `sharc` symbols (empty for a data-only module).
    pub fn addrmap(&self) -> Result<dkaddrmap::AddrMap> {
        crate::addrmap::module_map(
            self.cf.as_ref(),
            self.dsp.as_ref(),
            &self.name,
            &self.dkm.sha256,
        )
    }

    /// The compiler's names for the entries of [`Packed::addrmap`] (None: it has no entry the compiler named). They are written beside the
    /// map, not into it: the map holds what a move leaves alone and may be an input of a key, the names are for people.
    pub fn addrmap_names(&self) -> Result<Option<dkaddrmap::AddrNames>> {
        let map = self.addrmap()?;
        let names = match (&self.cf, &self.cf_names) {
            (Some(_), Some(n)) => crate::addrmap::module_names(&map, n),
            _ => None,
        };
        Ok(match (names, &self.cf_source_sha256) {
            (Some(n), source) => Some(n.with_source(source.clone())),
            (None, Some(source)) => Some(dkaddrmap::AddrNames::source_only(&map, source.clone())),
            (None, None) => None,
        })
    }

    /// Write the map to `file` and its names beside it (`x.addrmap.names.json`); a names file left by another build is removed when this one
    /// has none.
    pub fn write_addrmap(&self, file: &std::path::Path) -> Result<()> {
        let write = |p: &std::path::Path, text: &str| {
            std::fs::write(p, text).map_err(|e| err!("{}: {e}", p.display()))
        };
        write(file, &self.addrmap()?.to_json())?;
        if let Some(side) = dkaddrmap::names_path(file) {
            match self.addrmap_names()? {
                Some(n) => write(&side, &n.to_json())?,
                None => {
                    let _ = std::fs::remove_file(&side);
                }
            }
        }
        Ok(())
    }
}

/// A raw, non-dynamic module whose ColdFire object defines no `dk_module`: it can only be patched into an image (patchkit
/// fixtures such as test/cf-demo), never loaded as a `.dkm`.
pub fn patch_only(m: &Module) -> bool {
    !m.manifest.module.dynamic
        && matches!(m.manifest.module.kind, ModuleKind::Raw)
        && m.objects.iter().find(|o| o.arch == "cf").is_some_and(|o| {
            !o.symbols
                .iter()
                .any(|s| s.name == "dk_module" && s.section.is_some())
        })
}

/// Pack the modules `ids` for `device` in this process: one library for all of them (objects built when stale), or, when that load
/// fails (a module's build failed), one library per module so the failure is that module's and the others still pack. Patch-only
/// modules (`patch_only`) are left out of the result.
#[cfg(not(target_arch = "wasm32"))]
pub fn pack_all(
    root: &std::path::Path,
    ids: &[String],
    device: &str,
) -> Vec<(String, std::result::Result<Packed, String>)> {
    let source = crate::module::LibrarySource::default();
    let opts = PackOptions::for_device(root, device);
    let pack_in = |lib: &Library, id: &String| {
        if lib.get(id).is_some_and(patch_only) {
            return None;
        }
        Some((
            id.clone(),
            pack_module(lib, id, &opts).map_err(|e| e.to_string()),
        ))
    };
    match crate::module::selected_library(root, &source, false, ids, ids) {
        Ok(lib) => ids.iter().filter_map(|id| pack_in(&lib, id)).collect(),
        Err(_) => ids
            .iter()
            .filter_map(|id| {
                match crate::module::selected_library(
                    root,
                    &source,
                    false,
                    std::slice::from_ref(id),
                    std::slice::from_ref(id),
                ) {
                    Ok(lib) => pack_in(&lib, id),
                    Err(e) => Some((id.clone(), Err(e.to_string()))),
                }
            })
            .collect(),
    }
}

/// The firmware names (`cf.<name>`) an object uses: its undefined symbols that are named like one, or that an `externs` entry points at one. A `hook.*` target is a hook,
/// which the manifest's `[[hook]]` checks. Sorted, each once.
pub fn firmware_names(
    obj: &crate::dko::Dko,
    externs: &std::collections::BTreeMap<String, String>,
) -> Vec<String> {
    let defined: std::collections::BTreeSet<&str> = obj
        .symbols
        .iter()
        .filter(|s| s.section.is_some())
        .map(|s| s.name.as_str())
        .collect();
    let mut out = std::collections::BTreeSet::new();
    let referenced = obj
        .symbols
        .iter()
        .filter(|s| s.section.is_none())
        .map(|s| s.name.as_str())
        .chain(obj.relocs.iter().map(|r| r.symbol.as_str()));
    for n in referenced {
        if defined.contains(n) {
            continue;
        }
        let name = externs.get(n).map_or(n, String::as_str);
        if name.starts_with("cf.") {
            out.insert(name.to_string());
        }
    }
    out.into_iter().collect()
}

/// The object of a service with its firmware references renamed to the import names the port file resolves. An undefined symbol that has an entry in
/// `externs` takes the name of its target (`cf.<name>`, `hook.<hook>.tail|stock|ret|exit|exit.<n>`); an undefined symbol named like a firmware name (`cf.*`: what the
/// `dkfw` crate links) takes `dk_fw_<hash>`. Every other undefined symbol stays an import of the runtime.
pub fn firmware_imports(
    obj: &crate::dko::Dko,
    externs: &std::collections::BTreeMap<String, String>,
) -> Result<crate::dko::Dko> {
    // the ISA record covers the symbol names: check the object as built, then stamp the renamed one
    obj.require_isa_checked()?;
    let defined: std::collections::BTreeSet<&str> = obj
        .symbols
        .iter()
        .filter(|s| s.section.is_some())
        .map(|s| s.name.as_str())
        .collect();
    let map = |n: &str| -> Result<Option<String>> {
        if defined.contains(n) {
            return Ok(None);
        }
        match externs.get(n) {
            Some(t) => crate::fwnames::import_for_target(t).map(Some).ok_or_else(|| {
                Error(format!(
                    "extern {n} = {t:?}: a service names `cf.<name>` or `hook.<hook>.tail|stock|ret|exit|exit.<n>`"
                ))
            }),
            None if n.starts_with("cf.") => Ok(Some(crate::fwnames::fw_import(n))),
            None => Ok(None),
        }
    };
    let mut out = obj.clone();
    let mut seen = std::collections::BTreeSet::new();
    let mut symbols = vec![];
    for s in &obj.symbols {
        let mut s = s.clone();
        if s.section.is_none()
            && let Some(n) = map(&s.name)?
        {
            s.name = n;
        }
        if s.section.is_some() || seen.insert(s.name.clone()) {
            symbols.push(s);
        }
    }
    out.symbols = symbols;
    for r in &mut out.relocs {
        if let Some(n) = map(&r.symbol)? {
            r.symbol = n;
        }
    }
    out.stamp_isa();
    Ok(out)
}

/// Scope entries to the selected ColdFire object. The common object still
/// carries every entry shared by its targets, so those packs remain identical.
fn scope_cf_entries(
    service: &mut crate::dkm::Provided,
    selected: Option<&str>,
    overrides: impl Fn(&str) -> bool,
) {
    let applies = |devices: &[String]| {
        devices.is_empty()
            || match selected {
                Some(device) => devices.iter().any(|d| d == device),
                None => devices.iter().any(|d| !overrides(d)),
            }
    };
    service.hooks.retain(|(_, _, d)| applies(d));
    service.fills.retain(|(_, _, d)| applies(d));
    service.patches.retain(|(_, d)| applies(d));
}

/// An object placed in the peer CPU's processor section: a machine voice.
fn is_peer_place(place: &str) -> bool {
    place == peer_voice::PLACE
}

/// The runtime that Workbench queries need: a module with a `workbench/*.proto` declares queries.
fn queries_floor(dir: &std::path::Path) -> u32 {
    let declares = std::fs::read_dir(dir.join("workbench")).is_ok_and(|entries| {
        entries
            .flatten()
            .any(|e| e.path().extension().is_some_and(|x| x == "proto"))
    });
    if declares {
        crate::sdkgen::workbench_queries_runtime()
    } else {
        0
    }
}

/// Packs the objects of module `id` as they are in memory in `lib`.
pub fn pack_module(lib: &Library, id: &str, o: &PackOptions) -> Result<Packed> {
    let m = lib
        .get(id)
        .ok_or_else(|| Error(format!("no module {id}")))?;
    let objects = || m.objects.iter().zip(&m.manifest.object);
    let dynamic = m.manifest.module.dynamic;
    if !dynamic && objects().any(|(_, r)| is_peer_place(&r.place)) {
        return Err(err!(
            "{id}: a peer renderer or voice belongs to a run-time machine"
        ));
    }
    let service = m.manifest.module.service.is_some();
    let has_override = |device: &str| {
        objects().any(|(obj, r)| obj.arch == "cf" && r.devices.iter().any(|d| d == device))
    };
    let override_cf = service && o.device.as_deref().is_some_and(has_override);
    let cf: Vec<_> = objects()
        .filter(|(obj, r)| {
            obj.arch == "cf"
                && !is_peer_place(&r.place)
                && if service {
                    if override_cf {
                        o.device.as_ref().is_some_and(|dev| r.devices.contains(dev))
                    } else {
                        r.devices.is_empty()
                    }
                } else {
                    o.device
                        .as_ref()
                        .is_none_or(|dev| r.devices.is_empty() || r.devices.contains(dev))
                }
        })
        .collect();
    if cf.len() > 1 || (cf.is_empty() && !dynamic) {
        return Err(Error(format!(
            "{id} has {} ColdFire objects; a .dkm packs exactly one",
            cf.len()
        )));
    }
    let mut opts = crate::dkm::Options {
        name: o.name.clone().unwrap_or_else(|| id.to_string()),
        version: crate::dkm::parse_version(&m.manifest.module.version)?,
        trace: o.trace,
        stereo: false,
        gate: false,
        service: crate::module::service_of(m, o.device.as_deref())?,
        payloads: m.payloads.clone(),
        identity: None,
        display_name: None,
        interrupt: None,
    };
    // a content module says what it is in its header; a service file has no identity
    if !service {
        opts.identity = crate::module_identity::identity_of(&m.manifest.module)?;
        opts.display_name = crate::module_identity::display_name_of(&m.manifest.module)?;
    }
    // a DSP fill is built from the DSP object of this device and is left out of the file of the others; a ColdFire fill keeps its device mask
    opts.service = opts.service.take().map(|mut service| {
        let selected = o.device.as_deref().filter(|_| override_cf);
        scope_cf_entries(&mut service, selected, has_override);
        match &o.device {
            Some(dev) => service.for_device(dev),
            None => service,
        }
    });
    let takes = crate::service_takes::ServiceTakes::of(&m.manifest)?;
    // the declared handler, when the object of this device has it: `dkm::pack` then allows the `rte` it ends with
    if let Some(declared) = Interrupt::of(id, &m.manifest.interrupts)?
        && cf.iter().any(|(obj, _)| {
            obj.symbols
                .iter()
                .any(|s| s.name == declared.handler && s.section.is_some())
        })
    {
        declared.require_devices(o.device.as_slice())?;
        opts.interrupt = Some(declared.handler.to_string());
    }

    // a run-time module declares in `init`: `[[machine]]`/`[[fx]]` in module.toml; the table at 0x90 is the keys table
    let mut dsp: Vec<u8> = vec![];
    let mut dsp_obj = None;
    let mut track_table = false;
    let reg = if dynamic {
        let dev = o.device.clone().ok_or_else(|| {
            Error(format!(
                "a run-time module needs --device {}",
                crate::devdata::short_list()
            ))
        })?;
        let ports = &m.manifest.module.ports;
        if !m.manifest.module.builds_for(&dev) {
            return Err(Error(format!(
                "{id} is not built for {dev}: its ports are {}",
                ports.join(", ")
            )));
        }
        let selected =
            || objects().filter(|(_, r)| r.devices.is_empty() || r.devices.contains(&dev));
        let peer: Vec<_> = selected()
            .filter(|(_, r)| is_peer_place(&r.place))
            .collect();
        let sharc: Vec<_> = selected()
            .filter(|(o, r)| o.arch == "sharc" && !is_peer_place(&r.place))
            .collect();
        if sharc.len() > 1 {
            return Err(Error(format!(
                "{id} has {} DSP objects for {dev}; a .dkm packs one",
                sharc.len()
            )));
        }
        if peer.len() > 1 || (!peer.is_empty() && !sharc.is_empty()) {
            return Err(err!("{id}: {dev} needs exactly one renderer backend"));
        }
        let s = if let Some((obj, r)) = peer.first() {
            if r.devices.is_empty() || cf.len() != 1 {
                return Err(err!(
                    "{id}: a peer renderer needs explicit devices and one MAIN ColdFire object"
                ));
            }
            peer_voice::sections(m, &opts.name, &dev, obj)?
        } else {
            dsp_obj = sharc.first().map(|(o, _)| (*o).clone());
            crate::major3::sections(m, &opts.name, &dev, sharc.first().map(|(o, _)| *o))?
        };
        opts.stereo = s.stereo;
        opts.gate = s.gate;
        track_table = s.track_table;
        dsp = s.dsp;
        s.keys
    } else {
        vec![]
    };
    // a service may carry DSP code (its dispatch code behind the hook stubs of the image): one DSP object for the device, packed as a section without voices or effects.
    // The fills of DSP slots take the byte offset of their entry in that image.
    if !dynamic && m.manifest.module.role == Some(crate::module::ModuleRole::Service) {
        let any_sharc = m.objects.iter().any(|x| x.arch == "sharc");
        if any_sharc {
            let dev = o.device.clone().ok_or_else(|| {
                Error(format!(
                    "{id} has a DSP object: pack it with --device {}",
                    crate::devdata::short_list()
                ))
            })?;
            let sharc: Vec<_> = m
                .objects
                .iter()
                .zip(&m.manifest.object)
                .filter(|(x, r)| {
                    x.arch == "sharc"
                        && (r.devices.is_empty() || r.devices.iter().any(|d| *d == dev))
                })
                .collect();
            if sharc.len() > 1 {
                return Err(Error(format!(
                    "{id} has {} DSP objects for {dev}; a service file packs one",
                    sharc.len()
                )));
            }
            if let Some((obj, _)) = sharc.first() {
                dsp = crate::dkmdsp::pack_with_gate(
                    obj,
                    crate::register::device_id(&dev)?,
                    &[],
                    &[],
                    None,
                )?
                .0;
                if let Some(s) = opts.service.as_mut() {
                    let names: Vec<&str> = s.dsp_fills.iter().map(|f| f.entry.as_str()).collect();
                    let at = crate::dkmdsp::text_entries(obj, &names)?;
                    for (f, off) in s.dsp_fills.iter_mut().zip(at) {
                        f.offset = Some(off);
                    }
                }
                dsp_obj = Some((*obj).clone());
            }
        }
    }
    // a service file names firmware through import names that the runtime resolves from the port file (`fwnames::import_for_target`)
    let service_obj = match cf.first() {
        Some((dko, r)) if m.manifest.module.role == Some(crate::module::ModuleRole::Service) => {
            Some(firmware_imports(dko, &r.externs)?)
        }
        _ => None,
    };
    // the rule of the missing address, over the names the object really uses as well as the manifest's takes
    if let Some(takes) = &takes {
        // packing is per device and `cf` holds at most one object (more is refused above), so `first` is the object
        let used = match cf.first() {
            Some((dko, r)) => firmware_names(dko, &r.externs),
            None => vec![],
        };
        check_takes(takes, &used, o.ports.as_ref())?;
    }
    // a content module (not `core`: patched in, ours) never touches the protected windows of a device it is built for
    if m.manifest.module.category != "core"
        && let Some((dko, _)) = cf.first()
    {
        let devs = crate::devdata::all()
            .iter()
            .filter(|d| m.manifest.module.builds_for(&d.short));
        let descriptor = if let Some(w) = &o.workbench {
            w.descriptor.clone()
        } else if m.dir.as_os_str().is_empty() {
            None
        } else {
            crate::build::workbench_descriptor(&m.dir)?
        };
        crate::protect::check(
            id,
            dko,
            &crate::protect::windows_of(devs),
            descriptor.as_deref(),
        )?;
    }
    // a module without a directory (built from parts) has no `workbench.toml` unless its files gave a `workbench` part
    let runtime_floor = if let Some(w) = &o.workbench {
        w.runtime_floor
    } else if m.dir.as_os_str().is_empty() {
        0
    } else {
        crate::build::workbench_runtime_floor(&m.dir)?.max(queries_floor(&m.dir))
    };
    // what the module takes of the sample pools; a service file provides them and takes none
    let sample_client = (!service)
        .then(|| {
            crate::sample_client::claim(
                o.device.as_deref().and_then(crate::devdata::by_short),
                track_table,
                cf.first()
                    .is_some_and(|c| crate::sample_client::opens_a_pool(c.0)),
            )
        })
        .flatten();
    let bytes = crate::dkm::pack_keys_with_declared(
        service_obj.as_ref().or(cf.first().map(|c| c.0)),
        &reg,
        &dsp,
        &opts,
        &crate::dkm::Declared {
            section_names: cf.first().and_then(|(_, r)| m.names.get(&r.path)),
            service_imports: &m.manifest.service_imports,
            runtime_floor,
            claims: sample_client.as_slice(),
            platform_requires: &crate::platform_needs::KnownModules::new(lib, &o.known_manifests)?
                .platform_needs(m)?,
        },
    )?;
    let dkm = crate::dkm::Dkm::parse(&bytes)?;
    // a content module's tables agree with its manifest and keep the ids it committed
    if !service {
        crate::packed_declaration::PackedDeclaration::of_packed(&dkm)?
            .agrees_with(m, o.device.as_deref(), o.write_ids)
            .map_err(|e| err!("{id}: {e}"))?;
    }
    // the default key bindings must be bindable on every device the module is for, whichever path packs (the CLI, the browser, a card build)
    let devices = crate::port::target_devices(m.manifest.module.ports.iter().map(String::as_str));
    crate::key_binding_stock::KeyBindingStock::new(&crate::stock_keys::StockKeys::embedded())
        .check(
            &devices,
            &crate::key_binding_stock::BindingKeys::of_dkm(&dkm)?,
        )
        .map_err(|e| err!("{id}: {e}"))?;
    Ok(Packed {
        bytes,
        dkm,
        name: opts.name,
        cf: service_obj.or(cf.first().map(|c| c.0.clone())),
        // the compiler's names of the canonical object: the map's sidecar holds them (never the map itself, never the pack)
        cf_names: cf.first().and_then(|(_, r)| m.names.get(&r.path)).cloned(),
        cf_source_sha256: cf
            .first()
            .and_then(|(_, r)| m.provenance.get(&r.path))
            .map(|p| p.source_sha256.clone()),
        dsp: dsp_obj,
    })
}

#[cfg(test)]
mod tests {

    use crate::port::Take;
    use crate::service_takes::ServiceTakes;

    fn service(hooks: &[(&str, bool)]) -> ServiceTakes {
        ServiceTakes {
            id: "t/lfo".into(),
            target_ids: vec![],
            firmware: vec![],
            hooks: hooks
                .iter()
                .map(|(n, optional)| Take::new(*n, vec![], *optional))
                .collect(),
            patches: vec![],
        }
    }

    /// The packer is the first owner of the missing-address rule: a required hook with no site on a committed port of its devices is refused with the hook and the port
    /// named, an optional one is packed, and a required hook with no ports folder to check it is refused too.
    #[test]
    fn a_required_hook_the_ports_lack_is_refused_when_packing_and_an_optional_one_is_not() {
        let ports_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ports");
        let ports = crate::port::Registry::from_dir(&ports_dir).map_err(|e| e.0);
        let wave3 = "cf.lfo.hook.wave_name3";
        let lacking: Vec<String> = ports
            .as_ref()
            .unwrap()
            .ports
            .iter()
            .filter(|p| p.hook(wave3).is_none())
            .map(|p| p.id())
            .collect();
        assert!(!lacking.is_empty());
        let e = check_takes(&service(&[(wave3, false)]), &[], Some(&ports))
            .unwrap_err()
            .0;
        assert!(e.contains("t/lfo") && e.contains(wave3), "{e}");
        assert!(lacking.iter().any(|id| e.contains(id.as_str())), "{e}");
        assert!(check_takes(&service(&[(wave3, true)]), &[], Some(&ports)).is_ok());
        // a hook that every runtime port has, and no hook at all
        let mut limited = service(&[("cf.lfo.hook.wave_name", false)]);
        let reg = ports.as_ref().unwrap();
        let have: Vec<String> = reg
            .ports
            .iter()
            .filter(|p| p.hook("cf.lfo.hook.wave_name").is_some())
            .map(|p| p.port.device.clone())
            .collect();
        limited.target_ids = reg
            .ports
            .iter()
            .filter(|p| have.contains(&p.port.device))
            .map(|p| p.id())
            .collect();
        let r = check_takes(&limited, &[], Some(&ports));
        assert!(r.is_ok(), "limited to the devices that have it: {r:?}");
        assert!(check_takes(&service(&[]), &[], None).is_ok());
        let e = check_takes(&service(&[(wave3, false)]), &[], None)
            .unwrap_err()
            .0;
        assert!(e.contains("t/lfo") && e.contains("ports/"), "{e}");
        let missing = crate::port::Registry::from_dir(&ports_dir.join("nowhere")).map_err(|e| e.0);
        let e = check_takes(&service(&[(wave3, false)]), &[], Some(&missing))
            .unwrap_err()
            .0;
        assert!(
            e.contains("t/lfo") && e.contains("cannot be checked"),
            "{e}"
        );
        // an optional hook needs no ports at all
        assert!(check_takes(&service(&[(wave3, true)]), &[], None).is_ok());
    }
    use super::*;
    use crate::dko::{Dko, FORMAT};

    #[test]
    fn shared_service_keeps_shared_hooks_but_not_hooks_exclusive_to_an_override() {
        let hook = |name: &str, dev: &[&str]| {
            (
                name.into(),
                name.into(),
                dev.iter().map(|s| (*s).into()).collect(),
            )
        };
        let source = crate::dkm::Provided {
            service: "svc".into(),
            callback_order: None,
            exports: vec![],
            optional_hooks: vec![],
            hooks: vec![
                hook("all", &[]),
                hook("common", &["first", "second"]),
                hook("override", &["third"]),
            ],
            fills: vec![],
            dsp_fills: vec![],
            patches: vec![],
            pools: vec![],
            labels: vec![],
            uses: vec![],
        };
        let names = |s: crate::dkm::Provided| s.hooks.into_iter().map(|h| h.0).collect::<Vec<_>>();
        let mut default = source.clone();
        scope_cf_entries(&mut default, None, |d| d == "third");
        assert_eq!(names(default), ["all", "common"]);
        let mut specialized = source;
        scope_cf_entries(&mut specialized, Some("third"), |d| d == "third");
        assert_eq!(names(specialized), ["all", "override"]);
    }

    const HEAD: &str = "[module]\nid = \"test/pk\"\nversion = \"0.1.0\"\nname = \"PK\"\ncategory = \"test\"\ntype = \"raw\"\nauthor = \"digikit\"\nstatus = \"experimental\"\nsummary = \"s\"\n";

    /// An object of `arch` with no code: `pack_module` looks at the architecture before it reads anything else.
    fn dko(arch: &str) -> String {
        let o = Dko {
            format: FORMAT,
            arch: arch.into(),
            toolchain: Default::default(),
            sections: vec![],
            symbols: vec![],
            relocs: vec![],
        };
        serde_json::to_string(&o).unwrap()
    }

    /// A library of one module `test/pk` with the `[module]` keys `keys` and the objects `(arch, path)` in this order.
    fn library(keys: &str, objects: &[(&str, &str)]) -> Library {
        let mut text = format!("{HEAD}{keys}");
        for (_, path) in objects {
            text.push_str(&format!(
                "[[object]]\npath = \"{path}\"\nplace = \"cf.expansion\"\n"
            ));
        }
        let arch_of = |path: &str| {
            objects
                .iter()
                .find(|(_, p)| *p == path)
                .map(|(a, _)| *a)
                .unwrap()
        };
        let m = Module::from_parts(&text, &|p| Ok(dko(arch_of(p)))).unwrap();
        Library { modules: vec![m] }
    }

    fn refused(lib: &Library, device: Option<&str>) -> String {
        let o = PackOptions {
            device: device.map(String::from),
            ..Default::default()
        };
        match pack_module(lib, "test/pk", &o) {
            Ok(_) => panic!("the module must be refused"),
            Err(e) => e.0,
        }
    }

    /// The pack refuses a handler by who declares it and for which device, before it reads any code.
    #[test]
    fn an_interrupt_handler_is_packed_only_for_a_listed_module_and_device() {
        let declared = |id: &str| {
            let text = format!(
                "{}[[interrupt]]\nsource = \"cf.rtos.interrupt.pit1\"\nhandler = \"isr\"\n[[object]]\npath = \"a.dko.json\"\nplace = \"cf.expansion\"\n",
                HEAD.replace("test/pk", id)
            );
            let mut o: Dko = serde_json::from_str(&dko("cf")).unwrap();
            o.sections = vec![crate::dko::DkoSection {
                name: ".text".into(),
                kind: "text".into(),
                align: 2,
                size: 2,
                hex: "4e73".into(),
            }];
            o.symbols = vec![crate::dko::DkoSymbol {
                name: "isr".into(),
                section: Some(".text".into()),
                value: 0,
                global: true,
                size: 2,
            }];
            let object = serde_json::to_string(&o).unwrap();
            let m = Module::from_parts(&text, &|_| Ok(object.clone())).unwrap();
            Library { modules: vec![m] }
        };
        let refusal = |id: &str, device: Option<&str>| {
            let o = PackOptions {
                device: device.map(String::from),
                ..Default::default()
            };
            pack_module(&declared(id), id, &o)
                .err()
                .map(|e| e.0)
                .unwrap_or_default()
        };
        assert!(refusal("digikit/remote", Some("dt2")).contains("may not take"));
        for device in [Some("st"), None] {
            assert!(
                refusal("digikit/debug", device).contains("only"),
                "{device:?}"
            );
        }
    }

    /// A module that requires an id no pack knows is refused with the module and the id, instead of losing the need without a word.
    #[test]
    fn a_requires_that_is_no_known_module_is_refused() {
        let lib = library("requires = [\"core/nowhere\"]\n", &[("cf", "a.dko.json")]);
        let e = refused(&lib, None);
        assert!(e.contains("test/pk") && e.contains("core/nowhere"), "{e}");
    }

    #[test]
    fn a_module_with_two_coldfire_objects_or_none_is_refused() {
        let lib = library("", &[("cf", "a.dko.json"), ("cf", "b.dko.json")]);
        assert!(refused(&lib, None).contains("2 ColdFire objects"));
        // a module that is not dynamic and has none is refused the same way
        let lib = library("", &[("sharc", "d.dko.json")]);
        assert!(refused(&lib, None).contains("0 ColdFire objects"));
    }

    #[test]
    fn a_run_time_module_needs_a_device_that_its_ports_include() {
        let keys = "dynamic = true\nports = [\"dt2-1.17\"]\n";
        let lib = library(keys, &[("cf", "a.dko.json")]);
        assert!(refused(&lib, None).contains("needs --device"));
        let e = refused(&lib, Some("dn2"));
        assert!(
            e.contains("is not built for dn2") && e.contains("dt2-1.17"),
            "{e}"
        );
    }

    #[test]
    fn a_run_time_module_with_two_dsp_objects_for_the_device_is_refused() {
        let keys = "dynamic = true\n";
        let lib = library(
            keys,
            &[
                ("cf", "a.dko.json"),
                ("sharc", "d1.dko.json"),
                ("sharc", "d2.dko.json"),
            ],
        );
        assert!(refused(&lib, Some("dt2")).contains("2 DSP objects for dt2"));
    }

    /// A dynamic module of one ColdFire object and the DSP-side objects `(arch, place, requires)`, each with its own `requires` line.
    fn requiring(objects: &[(&str, &str, &str)]) -> Library {
        let mut text = format!("{HEAD}dynamic = true\n");
        text.push_str("[[object]]\npath = \"cf.dko.json\"\nplace = \"cf.expansion\"\n");
        for (i, (_, place, requires)) in objects.iter().enumerate() {
            text.push_str(&format!(
                "[[object]]\npath = \"d{i}.dko.json\"\nplace = \"{place}\"\nrequires = {requires}\n"
            ));
        }
        let arch_of = |path: &str| match path {
            "cf.dko.json" => "cf",
            p => objects[p[1..p.find('.').unwrap()].parse::<usize>().unwrap()].0,
        };
        let m = Module::from_parts(&text, &|p| Ok(dko(arch_of(p)))).unwrap();
        Library { modules: vec![m] }
    }

    #[test]
    fn an_object_that_requires_a_dsp_is_packed_only_for_the_devices_that_have_it() {
        let having = |dsp: &str| {
            crate::devdata::all()
                .iter()
                .find(|d| d.identity.capabilities.dsp == dsp)
                .map(|d| d.short.clone())
                .unwrap()
        };
        let (sharc, peer) = (having("sharc"), having("peer"));
        // both objects require the SHARC: a SHARC device has two DSP objects
        let both = requiring(&[
            ("sharc", "dsp.l2", "{ dsp = \"sharc\" }"),
            ("sharc", "dsp.l2", "{ dsp = \"sharc\" }"),
        ]);
        assert!(refused(&both, Some(&sharc)).contains(&format!("2 DSP objects for {sharc}")));
        // a SHARC object and a peer voice: each device selects one of them (its pack fails later, on the empty object, not on the selection)
        let split = requiring(&[
            ("sharc", "dsp.l2", "{ dsp = \"sharc\" }"),
            ("cf", "peer.voice", "{ dsp = \"peer\" }"),
        ]);
        for device in [sharc, peer] {
            let e = refused(&split, Some(&device));
            assert!(
                !e.contains("DSP objects") && !e.contains("renderer backend"),
                "{device}: {e}"
            );
        }
    }

    #[test]
    fn an_unknown_module_id_is_an_error_of_pack_module_and_an_error_entry_of_pack_all() {
        let e = match pack_module(&Library::default(), "test/nope", &PackOptions::default()) {
            Ok(_) => panic!("no such module"),
            Err(e) => e.0,
        };
        assert!(e.contains("no module test/nope"), "{e}");
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let packed = pack_all(&root, &["test/nope".to_string()], "dt2");
        assert_eq!(packed.len(), 1);
        assert_eq!(packed[0].0, "test/nope");
        assert!(packed[0].1.is_err());
    }

    #[test]
    fn a_content_module_with_a_protected_address_is_refused_and_a_core_module_is_not_checked() {
        // move.l #0xFC05C034,A0 (the flash controller of every device file) as the only code
        let code = [0x20u8, 0x7c, 0xfc, 0x05, 0xc0, 0x34];
        let o = Dko {
            format: FORMAT,
            arch: "cf".into(),
            toolchain: Default::default(),
            sections: vec![crate::dko::DkoSection {
                name: ".text".into(),
                kind: "text".into(),
                align: 4,
                size: code.len() as u32,
                hex: crate::error::hex(&code),
            }],
            symbols: vec![],
            relocs: vec![],
        };
        let json = serde_json::to_string(&o).unwrap();
        let build = |head: &str| {
            let text =
                format!("{head}[[object]]\npath = \"a.dko.json\"\nplace = \"cf.expansion\"\n");
            Library {
                modules: vec![Module::from_parts(&text, &|_| Ok(json.clone())).unwrap()],
            }
        };
        let e = refused(&build(HEAD), None);
        assert!(
            e.contains("protected window") && e.contains("0xfc05c034"),
            "{e}"
        );
        // MAIN-side code holding the FlexBus window address is refused too (a peer voice may hold it: see peer_voice tests)
        let flexbus = [0x20u8, 0x7c, 0x10, 0x00, 0x00, 0x00];
        let mut o2: Dko = serde_json::from_str(&json).unwrap();
        o2.sections[0].hex = crate::error::hex(&flexbus);
        let json2 = serde_json::to_string(&o2).unwrap();
        let text2 = format!("{HEAD}[[object]]\npath = \"a.dko.json\"\nplace = \"cf.expansion\"\n");
        let lib2 = Library {
            modules: vec![Module::from_parts(&text2, &|_| Ok(json2.clone())).unwrap()],
        };
        let e = refused(&lib2, None);
        assert!(
            e.contains("protected window") && e.contains("0x10000000"),
            "{e}"
        );
        // category "core": not checked here, so the next refusal is the ISA record
        let core = format!(
            "{}role = \"installer\"\n",
            HEAD.replace("category = \"test\"", "category = \"core\"")
        );
        let e = refused(&build(&core), None);
        assert!(!e.contains("protected window"), "{e}");
    }

    fn object(undefined: &[&str], relocs: &[&str]) -> crate::dko::Dko {
        use crate::dko::{Dko, DkoReloc, DkoSymbol, FORMAT};
        let mut symbols = vec![DkoSymbol {
            name: "entry".into(),
            section: Some(".text".into()),
            value: 0,
            global: true,
            size: 0,
        }];
        symbols.extend(undefined.iter().map(|n| DkoSymbol {
            name: (*n).into(),
            section: None,
            value: 0,
            global: true,
            size: 0,
        }));
        Dko {
            format: FORMAT,
            arch: "cf".into(),
            toolchain: Default::default(),
            sections: vec![],
            symbols,
            relocs: relocs
                .iter()
                .map(|n| DkoReloc {
                    section: ".text".into(),
                    offset: 0,
                    rtype: "abs32".into(),
                    symbol: (*n).into(),
                    addend: 0,
                })
                .collect(),
        }
    }

    /// The names a service uses come from its object: an undefined `cf.*` symbol or relocation, or an extern that points at one; a runtime import, a `hook.*` target and a
    /// defined symbol are not firmware names.
    #[test]
    fn the_names_an_object_uses_are_its_undefined_firmware_symbols() {
        let o = object(
            &["cf.a.fn.x", "dk_runtime_call", "cf.b.fn.y", "alias"],
            &["cf.c.fn.z"],
        );
        let externs = [
            ("alias".to_string(), "cf.d.fn.w".to_string()),
            ("cf.b.fn.y".to_string(), "hook.h.tail".to_string()),
        ]
        .into();
        assert_eq!(
            firmware_names(&o, &externs),
            ["cf.a.fn.x", "cf.c.fn.z", "cf.d.fn.w"]
        );
    }

    /// A service packed alone (no `ports` of the repository, no `[[firmware]]`) is refused for a name its object uses that a target port lacks, with the name and port in
    /// the line; a name every target has is packed; and with no ports to check against, a service that uses a name is refused, not packed unchecked.
    #[test]
    fn a_name_the_object_uses_and_a_port_lacks_is_refused_when_packing() {
        let ports_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ports");
        let ports = crate::port::Registry::from_dir(&ports_dir).map_err(|e| e.0);
        let reg = ports.as_ref().unwrap();
        let nowhere = firmware_names(&object(&["cf.nope.fn.gone"], &[]), &Default::default());
        let mut svc = service(&[]);
        svc.target_ids = reg.ports.iter().map(|p| p.id()).collect();
        let e = check_takes(&svc, &nowhere, Some(&ports)).unwrap_err().0;
        assert!(e.contains("t/lfo") && e.contains("cf.nope.fn.gone"), "{e}");
        assert!(check_takes(&svc, &[], Some(&ports)).is_ok());
        let e = check_takes(&svc, &nowhere, None).unwrap_err().0;
        assert!(e.contains("t/lfo") && e.contains("ports/"), "{e}");
    }

    /// A patch-only and a `[[firmware]]`-only service have a take that needs ports: without ports data they are refused with the service and the reason.
    #[test]
    fn a_patch_only_and_a_firmware_only_service_need_ports_to_be_packed() {
        let patch = ServiceTakes {
            patches: vec![Take::new("cf.p.patch.q", vec![], false)],
            ..service(&[])
        };
        let firmware = ServiceTakes {
            firmware: vec![Take::new("cf.p.fn.q", vec!["dt2".into()], false)],
            ..service(&[])
        };
        for s in [patch, firmware] {
            assert!(s.needs_ports());
            let e = check_takes(&s, &[], None).unwrap_err().0;
            assert!(e.contains("t/lfo") && e.contains("no ports/ folder"), "{e}");
        }
    }
}
