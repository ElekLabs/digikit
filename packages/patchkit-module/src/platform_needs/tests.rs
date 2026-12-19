use super::*;

fn manifest(id: &str, category: &str, role: &str, requires: &[&str]) -> String {
    let requires: Vec<String> = requires.iter().map(|r| format!("\"{r}\"")).collect();
    // the runtime states no version: it is the SDK release (`ModuleInfo::resolve_version`)
    let version = if role.contains("runtime") {
        ""
    } else {
        "version = \"0.1.0\"\n"
    };
    format!(
        "[module]\nid = \"{id}\"\n{version}name = \"N\"\ncategory = \"{category}\"\n{role}type = \"raw\"\nauthor = \"digikit\"\nstatus = \"experimental\"\nsummary = \"s\"\nrequires = [{}]\n",
        requires.join(", ")
    )
}

const ADAPTER: &str = "role = \"adapter\"\n";

fn module(text: &str) -> Module {
    Module::from_parts(text, &|p| Err(Error(format!("no file {p}")))).unwrap()
}

/// The facts of a library of the platform module `core/ui` (an adapter) and `core/runtime` (the runtime, which only orders a build).
fn known() -> KnownModules {
    let lib = Library {
        modules: vec![
            module(&manifest("core/ui", "core", ADAPTER, &[])),
            module(&manifest(
                "core/runtime",
                "core",
                "role = \"runtime\"\n",
                &[],
            )),
        ],
    };
    KnownModules::new(&lib, &[]).unwrap()
}

#[test]
fn a_platform_module_is_a_need_and_a_module_that_orders_the_build_is_not() {
    let m = module(&manifest(
        "test/m",
        "test",
        "",
        &["core/runtime", "core/ui"],
    ));
    assert_eq!(known().platform_needs(&m).unwrap(), vec!["core/ui"]);
}

#[test]
fn an_unknown_id_is_refused_naming_the_module_and_the_id() {
    let m = module(&manifest(
        "test/m",
        "test",
        "",
        &["core/ui", "core/nowhere"],
    ));
    let e = known().platform_needs(&m).unwrap_err().0;
    assert!(e.contains("test/m") && e.contains("core/nowhere"), "{e}");
}

#[test]
fn a_service_packs_no_needs_and_is_not_checked() {
    let text = manifest(
        "test/svc-x",
        "test",
        "role = \"service\"\nservice = \"svc-x\"\n",
        &["core/ui", "core/nowhere"],
    ) + "[[export]]\nname = \"dk_service_query_v1\"\n";
    let m = module(&text);
    assert!(known().platform_needs(&m).unwrap().is_empty());
}

/// A library of the one module learns the platform modules from manifests, as the browser build does.
#[test]
fn manifests_stand_in_for_modules_the_library_lacks() {
    let lib = Library {
        modules: vec![module(&manifest("test/m", "test", "", &["core/ui"]))],
    };
    let texts = [manifest("core/ui", "core", ADAPTER, &["core/runtime"])];
    let known = KnownModules::new(&lib, &texts).unwrap();
    assert_eq!(
        known.platform_needs(lib.get("test/m").unwrap()).unwrap(),
        vec!["core/ui"]
    );
}
