//! What a declaration must agree with outside its image: the rows of `[uses]`, the ids of module.toml and the committed list. The rules of the tables are `module_tables::check`'s.

use super::{ID_LIST, ModuleDeclaration, Unit};
use crate::module::Module;

const HEAD: &str = "[module]\nid = \"test/m\"\nversion = \"0.1.0\"\nname = \"M\"\ncategory = \"test\"\ntype = \"machine\"\nauthor = \"digikit\"\nstatus = \"experimental\"\nsummary = \"s\"\n[[machine]]\nid = \"pluck\"\n[[fx]]\nid = \"ascend\"\n";
const LIST: &str = "machine pluck\neffect ascend\nparameter pluck decay\nparameter ascend rate\n";

fn declared() -> ModuleDeclaration {
    let unit = |id: &str, routes| Unit {
        id: id.into(),
        routes,
    };
    ModuleDeclaration {
        machines: vec![unit("pluck", 0)],
        effects: vec![unit("ascend", 2)],
        parameters: vec![
            ("pluck".into(), "decay".into()),
            ("ascend".into(), "rate".into()),
        ],
        pages: 0,
        exports: vec![],
    }
}

fn module(uses: &str, list: Option<&str>) -> Module {
    Module::from_parts(&format!("{HEAD}{uses}"), &|path| match list {
        Some(list) if path == ID_LIST => Ok(list.to_string()),
        _ => Err(crate::error::Error(format!("no {path}"))),
    })
    .unwrap()
}

fn refusal(uses: &str, list: Option<&str>, device: &str) -> Option<String> {
    declared()
        .agrees_with(&module(uses, list), Some(device))
        .err()
        .map(|e| e.0)
}

const DN2: &str = "[uses.dn2]\n\"machines.param_rows\" = 1\n\"machines.page_rows\" = 1\n\"fx.param_rows\" = 2\n\"fx.send_rows\" = 1\n";

#[test]
fn a_module_that_states_what_its_tables_take_passes() {
    assert_eq!(refusal(DN2, Some(LIST), "dn2"), None);
    // a device with no page rows takes none
    let dt2 = DN2
        .replace("dn2", "dt2")
        .replace("page_rows\" = 1", "page_rows\" = 0");
    assert_eq!(refusal(&dt2, Some(LIST), "dt2"), None);
}

#[test]
fn rows_that_disagree_with_the_tables_are_refused() {
    let wrong = DN2.replace("\"fx.param_rows\" = 2", "\"fx.param_rows\" = 1");
    let why = refusal(&wrong, Some(LIST), "dn2").unwrap();
    assert!(
        why.contains("fx.param_rows") && why.contains("write 2"),
        "{why}"
    );
}

#[test]
fn the_tables_name_what_module_toml_names() {
    let mut other = declared();
    other.machines[0].id = "other".into();
    other.parameters[0].0 = "other".into();
    let list = LIST.replace("pluck", "other");
    let why = other
        .agrees_with(&module(DN2, Some(&list)), Some("dn2"))
        .unwrap_err()
        .0;
    assert!(why.contains("module.toml lists"), "{why}");
}

#[test]
fn a_missing_list_an_unlisted_id_and_a_removed_one_are_refused() {
    let why = refusal(DN2, None, "dn2").unwrap();
    assert!(why.contains(LIST.trim_end()), "{why}");
    let why = refusal(DN2, Some("machine pluck\neffect ascend\n"), "dn2").unwrap();
    assert!(
        why.contains("add the line `parameter pluck decay`"),
        "{why}"
    );
    // a module that lost its tables keeps its list
    let why = ModuleDeclaration::default()
        .agrees_with(&module("", Some(LIST)), Some("dn2"))
        .unwrap_err()
        .0;
    assert!(why.contains("`machine pluck` is removed"), "{why}");
}
