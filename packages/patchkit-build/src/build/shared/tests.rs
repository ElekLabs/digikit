use super::*;
use crate::dko::{DkoSymbol, FORMAT};

fn part(defined: &[&str], undefined: &[&str]) -> Dko {
    let sym = |n: &&str, section: Option<&str>| DkoSymbol {
        name: n.to_string(),
        section: section.map(String::from),
        value: 0,
        global: true,
    };
    Dko {
        format: FORMAT,
        arch: "cf".into(),
        toolchain: Default::default(),
        sections: vec![],
        symbols: defined
            .iter()
            .map(|n| sym(n, Some(".text")))
            .chain(undefined.iter().map(|n| sym(n, None)))
            .collect(),
        relocs: vec![],
    }
}

fn library(names: &[&str]) -> HashSet<String> {
    names.iter().map(|n| n.to_string()).collect()
}

#[test]
fn the_union_is_every_library_helper_that_a_part_uses_once() {
    let parts = [
        part(&["menu_draw"], &["__muldi3", "__udivdi3", "dk_ui_text"]),
        part(&["row_draw"], &["__muldi3", "__divdi3", "memcpy"]),
    ];
    let lib = library(&["__muldi3", "__udivdi3", "__divdi3", "__moddi3"]);
    assert_eq!(union(&parts, &lib), ["__divdi3", "__muldi3", "__udivdi3"]);
}

#[test]
fn a_name_a_part_defines_or_the_library_lacks_is_not_pulled() {
    let parts = [
        part(&["__muldi3"], &[]),
        part(&[], &["__muldi3", "__package_defined"]),
    ];
    assert!(union(&parts, &library(&["__muldi3"])).is_empty());
}
