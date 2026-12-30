use super::*;

fn manifest(role: &str, body: &str) -> Manifest {
    let head = format!(
        "[module]\nid = \"core/services/t\"\nversion = \"1\"\nname = \"t\"\ncategory = \"core\"\nrole = \"{role}\"\nservice = \"t\"\ntype = \"raw\"\nauthor = \"a\"\nstatus = \"experimental\"\nsummary = \"s\"\nports = [\"dt2-1.17\", \"dn2-1.12\"]\n"
    );
    toml::from_str(&format!("{head}{body}")).unwrap()
}

fn committed_ports() -> Registry {
    Registry::from_dir(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ports"))
        .unwrap()
}

/// Only a service resolves names through the port file, so only a service has takes.
#[test]
fn a_module_that_is_no_service_has_no_takes() {
    assert!(
        ServiceTakes::of(&manifest("adapter", ""))
            .unwrap()
            .is_none()
    );
}

/// A `[[patch]]` site is checked like a hook, a `[[firmware]]` name is too, and the line names the service, the name and the port.
#[test]
fn a_patch_and_a_firmware_name_no_port_has_are_lines_naming_them() {
    let m = manifest(
        "service",
        "[[patch]]\nname = \"cf.nope.patch.p\"\n\n[[firmware]]\nname = \"cf.nope.fn.f\"\ndevices = [\"dt2\"]\n",
    );
    let takes = ServiceTakes::of(&m).unwrap().unwrap();
    let lines = takes.missing_on_ports(&committed_ports(), []);
    for (name, port) in [
        ("cf.nope.patch.p", "dt2-1.17"),
        ("cf.nope.fn.f", "dt2-1.17"),
    ] {
        assert!(
            lines
                .iter()
                .any(|l| l.contains("core/services/t") && l.contains(name) && l.contains(port)),
            "{name}: {lines:?}"
        );
    }
}

/// A name declared twice, and a `[[firmware]]` that names every device of the module, are lines naming the name.
#[test]
fn a_duplicate_and_a_declaration_for_every_device_are_lines() {
    let m = manifest(
        "service",
        "[[firmware]]\nname = \"cf.nope.fn.f\"\ndevices = [\"dt2\", \"dn2\"]\n\n[[firmware]]\nname = \"cf.nope.fn.f\"\ndevices = [\"dn2\"]\n",
    );
    let takes = ServiceTakes::of(&m).unwrap().unwrap();
    let lines = takes.missing_on_ports(&committed_ports(), []);
    assert!(
        lines
            .iter()
            .any(|l| l.contains("cf.nope.fn.f") && l.contains("twice")),
        "{lines:?}"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.contains("cf.nope.fn.f") && l.contains("every device")),
        "{lines:?}"
    );
}

/// A name that is declared for a device that lacks it has one line, which says to correct the entry that is there and names the devices that have the name.
#[test]
fn a_declaration_for_a_device_that_lacks_the_name_says_to_correct_it() {
    let m = manifest(
        "service",
        "[[firmware]]\nname = \"cf.page.fn.native_library_sound\"\ndevices = [\"dt2\"]\n",
    );
    let takes = ServiceTakes::of(&m).unwrap().unwrap();
    assert_eq!(
        takes.missing_on_ports(&committed_ports(), []),
        [
            "core/services/t: firmware name `cf.page.fn.native_library_sound` has no address on the port dt2-1.17: correct `devices` of its [[firmware]] entry in the module's module.toml to the devices that have it: `devices = [\"dn2\"]`"
        ]
    );
}

/// A `when` filter is limited to the devices the module is built for, so a capability that another device has does not put that device outside the targets; a `devices`
/// list is kept as written.
#[test]
fn a_when_filter_is_limited_to_the_targets_and_an_explicit_device_is_not() {
    let head = "[module]\nid = \"core/services/t\"\nversion = \"1\"\nname = \"t\"\ncategory = \"core\"\nrole = \"service\"\nservice = \"t\"\ntype = \"raw\"\nauthor = \"a\"\nstatus = \"experimental\"\nsummary = \"s\"\nports = [\"dt2-1.17\"]\n";
    let hook = |filter: &str| {
        let m: Manifest = toml::from_str(&format!(
            "{head}[[hook]]\nname = \"cf.a\"\nentry = \"f\"\n{filter}\n"
        ))
        .unwrap();
        ServiceTakes::of(&m).unwrap().unwrap()
    };
    // dn2 has the capability, dt2 (the one target) has not: the hook is for no target
    assert!(hook("when = { sample_pool = \"ddr\" }").hooks.is_empty());
    assert_eq!(
        hook("when = { sample_pool = \"stock\" }").hooks[0].devices(),
        ["dt2"]
    );
    assert_eq!(hook("devices = [\"dn2\"]").hooks[0].devices(), ["dn2"]);
}

/// The targets of a service are its `[targets]` and its `ports` together, as the build picks devices (`devgen::targets_device`): a port in either is a target.
#[test]
fn the_targets_are_the_union_of_targets_and_ports() {
    let m = manifest("service", "[targets]\n\"dn2-1.11\" = \"x\"\n");
    let takes = ServiceTakes::of(&m).unwrap().unwrap();
    for id in ["dt2-1.17", "dn2-1.12", "dn2-1.11"] {
        assert!(takes.target_ids.iter().any(|t| t == id), "{id}");
    }
    assert_eq!(takes.target_ids.len(), 3);
}
