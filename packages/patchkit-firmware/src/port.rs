//! Port lockfiles: the types and the one reader are the crate `dkports` (re-exported here); patchkit adds the rules that need its own data: the devices of a module and the
//! hooks a port lacks.

pub use dkports::{Anchor, Fixup, Hook, Limits, Port, PortInfo, Region, Registry, Space};
#[cfg(not(target_arch = "wasm32"))]
pub use dkports::{
    PORT_FILE, concern_text, concern_text_opt, port_dirs, port_file_paths, port_text,
};

/// The short names of the devices a module is for, from the port ids of its `[targets]` (`<device>-<version>`) and `ports`: the devices a hook with no `devices` is for. No ids: every
/// runtime device.
pub fn target_devices<'a>(ids: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for id in ids {
        let d = id.split('-').next().unwrap_or(id).to_string();
        if !out.contains(&d) {
            out.push(d);
        }
    }
    if out.is_empty() {
        out = crate::devdata::all()
            .iter()
            .filter(|d| d.digikit_id.is_some())
            .map(|d| d.short.clone())
            .collect();
    }
    out
}

/// The hooks of a service (name, devices it is for; empty: `module_devices`, `optional`) that are not `optional` and have no site on a committed port of a device they are for:
/// a hook that a firmware lacks is declared `optional`, which installs it exactly where the port has its site. One line for each hook and port. A device the hook is for that
/// has no committed port at all is a line too (its sites cannot be checked). `patchkit pack` refuses a service with any line, and `patchkit-tools service-check` reports the same lines:
/// this is the one place of the rule, and the loader drops a hook with no site only when it carries the optional bit the packer wrote. `target_ids` are the port ids of the
/// module's `[targets]` (`<device>-<version>`): only those ports are checked, so a hook missing from a reference port the module does not target (a patchkit-only reference port)
/// does not block it; none: every committed port of the devices.
pub fn hooks_missing_on_ports(
    hooks: &[(String, Vec<String>, bool)],
    module_devices: &[String],
    target_ids: &[String],
    reg: &Registry,
) -> Vec<String> {
    let mut out = vec![];
    for (name, devices, optional) in hooks {
        if *optional {
            continue;
        }
        let on = if devices.is_empty() {
            module_devices
        } else {
            devices
        };
        for d in on {
            if !reg.ports.iter().any(|p| p.port.device == *d) {
                out.push(format!(
                    "[[hook]] `{name}` is for {d}, which has no committed port in ports/: its hook site cannot be checked"
                ));
            }
        }
        for p in reg.ports.iter().filter(|p| {
            on.contains(&p.port.device) && (target_ids.is_empty() || target_ids.contains(&p.id()))
        }) {
            if p.hook(name).is_none() {
                out.push(format!(
                    "[[hook]] `{name}` has no site on the port {}: declare the hook `optional` when that firmware lacks it, or limit it to the devices that have it",
                    p.id()
                ));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn committed_ports() -> Registry {
        Registry::from_dir(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ports"))
            .unwrap()
    }

    /// The rule of the missing hook site is one function: a required hook with no site on a committed port of a device it is for (the module's devices when it names none) is a
    /// line, an optional one is none, and a device with no committed port at all cannot be checked, which is a line too (never a silent pass).
    #[test]
    fn a_required_hook_needs_a_site_on_every_port_of_its_devices_and_the_ports_to_check() {
        let reg = committed_ports();
        let both = target_devices([]);
        let name = "cf.lfo.hook.wave_name3".to_string();
        let on = |p: &Port| p.hook(&name).is_some();
        let lacking: Vec<&Port> = reg
            .ports
            .iter()
            .filter(|p| both.contains(&p.port.device) && !on(p))
            .collect();
        assert!(!lacking.is_empty() && reg.ports.iter().any(on));
        let required = hooks_missing_on_ports(&[(name.clone(), vec![], false)], &both, &[], &reg);
        assert_eq!(
            required.len(),
            lacking.len(),
            "required, absent on a port: {required:?}"
        );
        for p in &lacking {
            assert!(required.iter().any(|l| l.contains(&p.id())), "{}", p.id());
        }
        assert!(
            hooks_missing_on_ports(&[(name.clone(), vec![], true)], &both, &[], &reg).is_empty(),
            "optional: no line"
        );
        // named devices replace the module's: only those with the site are for it
        let having: Vec<String> = reg
            .ports
            .iter()
            .filter(|p| on(p))
            .map(|p| p.port.device.clone())
            .collect();
        assert!(
            hooks_missing_on_ports(&[(name.clone(), having, false)], &both, &[], &reg).is_empty()
        );
        let none = Registry::default();
        let lines = hooks_missing_on_ports(&[(name.clone(), vec![], false)], &both, &[], &none);
        assert!(
            lines.iter().any(|l| l.contains("no committed port")),
            "no ports: {lines:?}"
        );
        assert!(
            hooks_missing_on_ports(&[(name, vec![], true)], &both, &[], &none).is_empty(),
            "an optional hook needs no port"
        );
    }

    /// Only the ports of the module's `[targets]` are checked: a hook with its site on the targeted version and none on a reference port of the same device that the module does
    /// not target (a patchkit-only port can lack a site of the current firmware) packs; targeting that port brings the line back.
    #[test]
    fn a_hook_missing_only_from_a_port_the_module_does_not_target_is_not_missing() {
        let hook = "cf.lfo.hook.wave_name";
        let committed = committed_ports();
        let port = committed
            .ports
            .iter()
            .find(|p| p.hook(hook).is_some())
            .unwrap();
        let (device, version) = (port.port.device.clone(), port.port.version.clone());
        let ports_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ports");
        let text = super::port_text(&ports_dir.join(port.id())).unwrap();
        let reference = text
            .replace(&format!("version = \"{version}\""), "version = \"0.0\"")
            .replace(
                &format!("name = \"{hook}\""),
                &format!("name = \"{hook}.absent\""),
            );
        let reg = Registry::from_texts([text.as_str(), reference.as_str()]).unwrap();
        let reference_id = format!("{device}-0.0");
        assert!(reg.by_id(&port.id()).unwrap().hook(hook).is_some());
        assert!(reg.by_id(&reference_id).unwrap().hook(hook).is_none());
        let hooks = [(hook.to_string(), vec![], false)];
        let devices = target_devices([port.id().as_str()]);
        let targeted = [port.id()];
        assert!(hooks_missing_on_ports(&hooks, &devices, &targeted, &reg).is_empty());
        let both = [port.id(), reference_id.clone()];
        let lines = hooks_missing_on_ports(&hooks, &devices, &both, &reg);
        assert!(
            lines.len() == 1 && lines[0].contains(&reference_id),
            "{lines:?}"
        );
        // no target ids: every committed port of the devices
        assert_eq!(hooks_missing_on_ports(&hooks, &devices, &[], &reg).len(), 1);
    }

    #[test]
    fn the_devices_of_a_module_are_those_of_its_target_ports_and_every_runtime_device_without() {
        let runtime = target_devices([]);
        assert!(runtime.len() >= 2);
        let ids: Vec<String> = runtime
            .iter()
            .flat_map(|d| [format!("{d}-1.17"), format!("{d}-1.11")])
            .collect();
        assert_eq!(target_devices(ids.iter().map(String::as_str)), runtime);
        let first = format!("{}-1.17", runtime[0]);
        assert_eq!(target_devices([first.as_str()]), [runtime[0].clone()]);
    }
}
