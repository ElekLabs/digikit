use super::*;
use crate::module::Manifest;

fn info(module: &str) -> ModuleInfo {
    let text = format!(
        "[module]\nid = \"tools/x\"\nversion = \"0.1.0\"\nname = \"X\"\nstatus = \"stable\"\nsummary = \"s\"\n{module}"
    );
    toml::from_str::<Manifest>(&text).unwrap().module
}

fn of(m: &ModuleInfo) -> Option<(u8, u8, String)> {
    identity_of(m)
        .unwrap()
        .map(|i| (i.kind(), i.category(), i.author().to_string()))
}

#[test]
fn the_module_table_gives_the_type_category_and_author() {
    use dkheader::{category, module_type};
    for (ty, cat, kind, group) in [
        (
            "machine",
            "machines",
            module_type::MACHINE,
            category::MACHINES,
        ),
        ("fx", "fx", module_type::FX, category::FX),
        ("lfo-shape", "lfo", module_type::LFO_SHAPE, category::LFO),
        ("tool", "tools", module_type::TOOL, category::TOOLS),
        ("raw", "core", module_type::RAW, category::CORE),
        ("tool", "test", module_type::TOOL, category::TEST),
        ("tool", "other", module_type::TOOL, category::OTHER),
    ] {
        let m = info(&format!(
            "category = \"{cat}\"\ntype = \"{ty}\"\nauthor = \"fadedlimes\"\n"
        ));
        assert_eq!(of(&m), Some((kind, group, "fadedlimes".into())), "{ty}");
    }
}

#[test]
fn a_framework_has_no_identity_and_a_bad_author_is_refused_with_the_module_named() {
    let m = info("category = \"core\"\ntype = \"framework\"\nauthor = \"digikit\"\n");
    assert_eq!(of(&m), None);
    for bad in ["", "sixteen-chars-xyz", "tab\\there"] {
        let m = info(&format!(
            "category = \"tools\"\ntype = \"tool\"\nauthor = \"{bad}\"\n"
        ));
        let e = identity_of(&m).unwrap_err().to_string();
        assert!(e.contains("tools/x") && e.contains("author"), "{bad}: {e}");
    }
}

#[test]
fn an_unknown_category_is_refused_with_the_module_and_the_allowed_names() {
    let m = info("category = \"machine\"\ntype = \"machine\"\nauthor = \"digikit\"\n");
    let e = identity_of(&m).unwrap_err().to_string();
    assert!(
        e.contains("tools/x") && e.contains("module.toml") && e.contains("\"machine\""),
        "{e}"
    );
    assert!(e.contains("machines, fx, lfo, tools, core"), "{e}");
}
