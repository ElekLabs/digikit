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
