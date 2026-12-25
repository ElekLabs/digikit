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

/// The anchors of `port` that a declared name stands for: the name itself or, for a multi-site rule, `name.<n>`.
pub fn anchors_of<'a>(port: &'a Port, decl: &str) -> Vec<&'a str> {
    port.anchor
        .iter()
        .map(|a| a.name.as_str())
        .filter(|n| {
            *n == decl
                || n.strip_prefix(decl)
                    .and_then(|r| r.strip_prefix('.'))
                    .is_some_and(|r| !r.is_empty() && r.bytes().all(|c| c.is_ascii_digit()))
        })
        .collect()
}

/// What a service takes from the firmware by name: a hook site or a firmware function, data object or value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TakeKind {
    Hook,
    Name,
}

impl TakeKind {
    fn on(self, p: &Port, name: &str) -> bool {
        match self {
            TakeKind::Hook => p.hook(name).is_some(),
            TakeKind::Name => !anchors_of(p, name).is_empty(),
        }
    }

    /// What to do about a declaration that no longer does anything.
    fn drop_declaration(self) -> &'static str {
        match self {
            TakeKind::Hook => "drop `devices`",
            TakeKind::Name => "remove this [[firmware]] entry",
        }
    }

    /// What to do about a name a port lacks, with the devices that have it: the lines to add, or for a name that is `declared` the change to the `devices` of its entry (a second
    /// entry would be a name declared twice).
    fn declare_action(self, name: &str, having: &[String], declared: bool) -> String {
        let list = having
            .iter()
            .map(|d| format!("\"{d}\""))
            .collect::<Vec<_>>()
            .join(", ");
        match (self, having.is_empty()) {
            (TakeKind::Hook, false) => format!(
                "limit the hook to the devices that have it with `devices = [{list}]` in its [[hook]] (or [[patch]]) entry in the module's module.toml (`optional` is for a difference between firmware versions of one device)"
            ),
            (TakeKind::Hook, true) => "no checked port has this hook: check its name (`optional` is for a difference between firmware versions of one device)".to_string(),
            (TakeKind::Name, false) if declared => format!(
                "correct `devices` of its [[firmware]] entry in the module's module.toml to the devices that have it: `devices = [{list}]`"
            ),
            (TakeKind::Name, false) => format!(
                "declare it in the module's module.toml, and guard the use on the other devices:\n[[firmware]]\nname = \"{name}\"\ndevices = [{list}]"
            ),
            (TakeKind::Name, true) => "no checked port has this name: check its name".to_string(),
        }
    }

    fn word(self) -> &'static str {
        match self {
            TakeKind::Hook => "hook",
            TakeKind::Name => "firmware name",
        }
    }
}

/// One thing a service takes from the firmware: the name of a hook, patch site, function, data object or value, the devices it is for (empty: every device of the module) and
/// whether it is `optional` (a difference between firmware versions of one device). The one input type of the rule [`takes_missing_on_ports`], whoever reads the manifest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Take {
    name: String,
    devices: Vec<String>,
    optional: bool,
}

impl Take {
    /// A take of `name` for `devices` (empty: the module's devices).
    pub fn new(name: impl Into<String>, devices: Vec<String>, optional: bool) -> Take {
        Take {
            name: name.into(),
            devices,
            optional,
        }
    }

    /// The name on the port.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The devices it is for; empty: every device of the module.
    pub fn devices(&self) -> &[String] {
        &self.devices
    }

    /// Whether it installs only where the port has it.
    pub fn optional(&self) -> bool {
        self.optional
    }
}

/// The rule of a missing address, for the takes of one service (name, devices it is for, `optional`). A take with no `devices` is for `module_devices`; it is a line for each
/// committed port of those devices (only the ports in `target_ids`, none: every port) that lacks it, and for each device with no committed port at all (its sites cannot be
/// checked). A take with `devices` ("only these devices have it") is a line when a port of those devices lacks it, and a stale one when every checked port of the module has it
/// all the same, so the list of declarations cannot rot. An `optional` take is no line: it installs where the port has its site. This is the one place of the rule:
/// `patchkit pack`, `patchkit-tools service-check` and the port builder (`patchkit port build`) all call it. `patchkit pack` refuses a service with any line, and the loader drops
/// a hook with no site only when it carries the optional bit the packer wrote. `target_ids` are the port ids of the module's `[targets]` (`<device>-<version>`): a name missing
/// from a reference port the module does not target (a patchkit-only reference port) does not block it.
pub fn takes_missing_on_ports(
    kind: TakeKind,
    takes: &[Take],
    module_devices: &[String],
    target_ids: &[String],
    reg: &Registry,
) -> Vec<String> {
    let w = kind.word();
    let checked = |d: &str| {
        reg.ports
            .iter()
            .filter(|p| {
                p.port.device == d && (target_ids.is_empty() || target_ids.contains(&p.id()))
            })
            .collect::<Vec<_>>()
    };
    let mut out = vec![];
    for (i, t) in takes.iter().enumerate() {
        let (name, devices) = (t.name(), t.devices());
        let common = |o: &Take| {
            o.name == t.name
                && (o.devices.is_empty()
                    || devices.is_empty()
                    || o.devices.iter().any(|d| devices.contains(d)))
        };
        if takes[..i].iter().any(common) {
            out.push(format!(
                "{w} `{name}` is declared twice for a common device: one declaration for each device"
            ));
            continue;
        }
        for d in devices.iter().filter(|d| !module_devices.contains(d)) {
            out.push(format!(
                "{w} `{name}` is declared for {d}, which the module does not target: drop it from `devices`"
            ));
        }
        // a hook's or patch site's `devices` is also the device mask in its `HOOKS` entry (all of them is not mask 0), so only a name's declaration is stale when it covers every device
        if kind == TakeKind::Name
            && !devices.is_empty()
            && module_devices.iter().all(|d| devices.contains(d))
        {
            out.push(format!(
                "{w} `{name}` is declared for {}, every device of the module: {}",
                devices.join(", "),
                kind.drop_declaration()
            ));
        }
        if t.optional {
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
                    "{w} `{name}` is for {d}, which has no committed port in ports/: it cannot be checked"
                ));
            }
        }
        let lacking: Vec<&Port> = reg
            .ports
            .iter()
            .filter(|p| {
                on.contains(&p.port.device)
                    && (target_ids.is_empty() || target_ids.contains(&p.id()))
                    && !kind.on(p, name)
            })
            .collect();
        let lacking_none = lacking.is_empty();
        if !lacking_none {
            // the devices whose every checked port has the name: where the use stays
            let having: Vec<String> = module_devices
                .iter()
                .filter(|d| {
                    let ports = checked(d);
                    !ports.is_empty() && ports.iter().all(|p| kind.on(p, name))
                })
                .cloned()
                .collect();
            let action = kind.declare_action(name, &having, !devices.is_empty());
            for p in lacking {
                out.push(format!(
                    "{w} `{name}` has no address on the port {}: {action}",
                    p.id()
                ));
            }
        }
        // a declaration whose own devices lack the name has its line above: to say that it is stale too would give a second, contrary action
        if !devices.is_empty() && lacking_none {
            let others: Vec<&Port> = module_devices
                .iter()
                .filter(|d| !devices.contains(d))
                .flat_map(|d| checked(d))
                .collect();
            if !others.is_empty() && others.iter().all(|p| kind.on(p, name)) {
                out.push(format!(
                    "{w} `{name}` is declared for {} only, but every other port of the module has it: {}",
                    devices.join(", "),
                    kind.drop_declaration()
                ));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hook_lines(
        hooks: &[Take],
        module_devices: &[String],
        target_ids: &[String],
        reg: &Registry,
    ) -> Vec<String> {
        takes_missing_on_ports(TakeKind::Hook, hooks, module_devices, target_ids, reg)
    }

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
        let required = hook_lines(&[Take::new(name.clone(), vec![], false)], &both, &[], &reg);
        assert_eq!(
            required.len(),
            lacking.len(),
            "required, absent on a port: {required:?}"
        );
        for p in &lacking {
            assert!(required.iter().any(|l| l.contains(&p.id())), "{}", p.id());
        }
        assert!(
            hook_lines(&[Take::new(name.clone(), vec![], true)], &both, &[], &reg).is_empty(),
            "optional: no line"
        );
        // named devices replace the module's: only those with the site are for it
        let having: Vec<String> = reg
            .ports
            .iter()
            .filter(|p| on(p))
            .map(|p| p.port.device.clone())
            .collect();
        assert!(hook_lines(&[Take::new(name.clone(), having, false)], &both, &[], &reg).is_empty());
        let none = Registry::default();
        let lines = hook_lines(&[Take::new(name.clone(), vec![], false)], &both, &[], &none);
        assert!(
            lines.iter().any(|l| l.contains("no committed port")),
            "no ports: {lines:?}"
        );
        assert!(
            hook_lines(&[Take::new(name, vec![], true)], &both, &[], &none).is_empty(),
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
        let hooks = [Take::new(hook, vec![], false)];
        let devices = target_devices([port.id().as_str()]);
        let targeted = [port.id()];
        assert!(hook_lines(&hooks, &devices, &targeted, &reg).is_empty());
        let both = [port.id(), reference_id.clone()];
        let lines = hook_lines(&hooks, &devices, &both, &reg);
        assert!(
            lines.len() == 1 && lines[0].contains(&reference_id),
            "{lines:?}"
        );
        // no target ids: every committed port of the devices
        assert_eq!(hook_lines(&hooks, &devices, &[], &reg).len(), 1);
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

    /// A made-up port of `device` with the firmware name `cf.x.fn.f` and the hook `cf.x.hook.h` when the device has them.
    fn made_up(device: &str, name: bool, hook: bool) -> Port {
        let hex = "a".repeat(64);
        let anchor = |n: &str| {
            format!(
                "[[anchor]]\nname=\"{n}\"\ncpu=\"cf\"\naddr=0x4000_0200\nlen=6\nsha256=\"{hex}\"\nmark=\"D\"\nrule=\"r\"\n"
            )
        };
        let mut text = format!(
            "[port]\ndevice=\"{device}\"\nversion=\"1\"\nsyx_sha256=\"{hex}\"\nmain_sha256=\"{hex}\"\nresolved_by=\"t\"\n[limits]\ncontainer_max=1\nmain_staged_max=1\n"
        );
        text += &anchor("cf.x.site.y");
        if name {
            text += &anchor("cf.x.fn.f");
        }
        if hook {
            text += "[[hook]]\nname=\"cf.x.hook.h\"\nsite=\"cf.x.site.y\"\nmode=\"replace\"\nlen=6\nkind=\"raw\"\ncheck=\"0000000000000000\"\n";
        }
        Port::parse(&text).unwrap()
    }

    fn take(devices: &[&str], optional: bool) -> Vec<Take> {
        vec![named("cf.x.fn.f", devices, optional)]
    }

    fn named(name: &str, devices: &[&str], optional: bool) -> Take {
        Take::new(
            name,
            devices.iter().map(|d| d.to_string()).collect(),
            optional,
        )
    }

    fn pair(a_has: bool, b_has: bool) -> (Registry, Vec<String>) {
        let reg = Registry {
            ports: vec![made_up("a", a_has, a_has), made_up("b", b_has, b_has)],
        };
        (reg, vec!["a".into(), "b".into()])
    }

    /// A name that a device the service targets lacks is a line naming the name and the port; `devices` says that the others have it; `optional` is for versions.
    #[test]
    fn a_name_one_target_lacks_must_be_declared_for_the_devices_that_have_it() {
        let (reg, devices) = pair(true, false);
        let undeclared =
            takes_missing_on_ports(TakeKind::Name, &take(&[], false), &devices, &[], &reg);
        assert!(
            undeclared.len() == 1
                && undeclared[0].contains("cf.x.fn.f")
                && undeclared[0].contains("b-1"),
            "{undeclared:?}"
        );
        // declared: the name resolves to 0 on b
        let declared =
            takes_missing_on_ports(TakeKind::Name, &take(&["a"], false), &devices, &[], &reg);
        assert!(declared.is_empty(), "{declared:?}");
        // declared for a device that lacks it
        let wrong = takes_missing_on_ports(
            TakeKind::Name,
            &take(&["a", "b"], false),
            &devices,
            &[],
            &reg,
        );
        assert!(wrong.iter().any(|l| l.contains("b-1")), "{wrong:?}");
    }

    /// A declaration that no target needs (every port has the name, or none) is a line, so the list cannot rot.
    #[test]
    fn a_declaration_that_is_no_longer_needed_is_a_line() {
        let (reg, devices) = pair(true, true);
        let stale =
            takes_missing_on_ports(TakeKind::Name, &take(&["a"], false), &devices, &[], &reg);
        assert!(
            stale.len() == 1 && stale[0].contains("cf.x.fn.f"),
            "{stale:?}"
        );
        let (reg, devices) = pair(false, false);
        let none =
            takes_missing_on_ports(TakeKind::Name, &take(&["a"], false), &devices, &[], &reg);
        assert!(!none.is_empty(), "{none:?}");
        let undeclared =
            takes_missing_on_ports(TakeKind::Name, &take(&[], false), &devices, &[], &reg);
        assert_eq!(undeclared.len(), 2, "{undeclared:?}");
    }

    /// A hook for one device, and an `optional` hook between firmware versions, are no lines; a hook that the devices disagree on and no declaration explains is.
    #[test]
    fn a_hook_is_limited_with_devices_or_optional_between_versions() {
        let (reg, devices) = pair(true, false);
        let hook = |devices: &[&str], optional: bool| vec![named("cf.x.hook.h", devices, optional)];
        assert!(hook_lines(&hook(&["a"], false), &devices, &[], &reg).is_empty());
        assert!(hook_lines(&hook(&[], true), &devices, &[], &reg).is_empty());
        assert_eq!(hook_lines(&hook(&[], false), &devices, &[], &reg).len(), 1);
        let (reg, devices) = pair(true, true);
        assert_eq!(
            hook_lines(&hook(&["a"], false), &devices, &[], &reg).len(),
            1
        );
    }

    /// A declaration whose devices cover every target of the module, a name declared twice for a common device, and a device the module does not target are each a line
    /// that names the name.
    #[test]
    fn a_wrong_declaration_is_a_line_naming_the_name() {
        let (reg, devices) = pair(true, false);
        let all = takes_missing_on_ports(
            TakeKind::Name,
            &take(&["a", "b"], false),
            &devices,
            &[],
            &reg,
        );
        assert!(
            all.iter()
                .any(|l| l.contains("cf.x.fn.f") && l.contains("every device of the module")),
            "{all:?}"
        );
        // a name that every port has asks to remove the [[firmware]] entry; a hook asks to drop `devices`
        let (reg2, devices2) = pair(true, true);
        let stale =
            takes_missing_on_ports(TakeKind::Name, &take(&["a"], false), &devices2, &[], &reg2);
        assert!(
            stale.iter().any(|l| l.contains("cf.x.fn.f")
                && l.contains("[[firmware]]")
                && !l.contains("`devices`")),
            "{stale:?}"
        );
        let stale = takes_missing_on_ports(
            TakeKind::Hook,
            &[named("cf.x.hook.h", &["a"], false)],
            &devices2,
            &[],
            &reg2,
        );
        assert!(
            stale
                .iter()
                .any(|l| l.contains("cf.x.hook.h") && l.contains("drop `devices`")),
            "{stale:?}"
        );
        // a name a port lacks: declare it in module.toml with the devices that have it
        let lacking =
            takes_missing_on_ports(TakeKind::Name, &take(&[], false), &devices, &[], &reg);
        assert!(
            lacking.iter().any(|l| l.contains("cf.x.fn.f")
                && l.contains("module.toml")
                && l.contains("devices = [\"a\"]")
                && !l.contains("facet")),
            "{lacking:?}"
        );
        let twice = [
            named("cf.x.fn.f", &["a"], false),
            named("cf.x.fn.f", &["a"], false),
        ];
        let lines = takes_missing_on_ports(TakeKind::Name, &twice, &devices, &[], &reg);
        assert!(
            lines
                .iter()
                .any(|l| l.contains("cf.x.fn.f") && l.contains("twice")),
            "{lines:?}"
        );
        // one declaration for each of disjoint devices is fine
        let disjoint = [
            named("cf.x.hook.h", &["a"], false),
            named("cf.x.hook.h", &["b"], false),
        ];
        let lines = takes_missing_on_ports(TakeKind::Hook, &disjoint, &devices, &[], &reg);
        assert!(!lines.iter().any(|l| l.contains("twice")), "{lines:?}");
        let outside = takes_missing_on_ports(
            TakeKind::Name,
            &take(&["a", "c"], false),
            &devices,
            &[],
            &reg,
        );
        assert!(
            outside
                .iter()
                .any(|l| l.contains("cf.x.fn.f") && l.contains("does not target")),
            "{outside:?}"
        );
    }
}
