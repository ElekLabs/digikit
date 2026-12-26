use super::*;
use crate::dko::{DkoSymbol, FORMAT};

fn part(defined: &[&str], undefined: &[&str]) -> Dko {
    let sym = |n: &&str, section: Option<&str>| DkoSymbol {
        name: n.to_string(),
        section: section.map(String::from),
        value: 0,
        global: true,
        size: 0,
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

struct Fixed(Vec<(&'static str, &'static str)>);

impl Keys for Fixed {
    fn computed(&self, object: &Path) -> Option<String> {
        self.0
            .iter()
            .find(|(p, _)| object.ends_with(p))
            .map(|(_, k)| k.to_string())
    }
}

#[test]
fn the_hash_follows_the_keys_of_the_parts_not_a_sidecar() {
    let parts = [PathBuf::from("a.dko.json"), PathBuf::from("b.dko.json")];
    let key = |a: &'static str, b: &'static str| {
        hash_of(
            &part_keys(&parts, &Fixed(vec![("a.dko.json", a), ("b.dko.json", b)])).unwrap(),
            "tc",
        )
    };
    assert_eq!(key("1", "2"), key("1", "2"));
    assert_ne!(key("1", "2"), key("1", "3"));
    assert_ne!(key("1", "2"), key("2", "1"));
}

#[test]
fn a_part_with_no_computable_key_fails_the_hash_naming_it() {
    let parts = [PathBuf::from("a.dko.json"), PathBuf::from("b.dko.json")];
    let e = part_keys(&parts, &Fixed(vec![("a.dko.json", "1")]))
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("b.dko.json") && e.contains("cannot be computed"),
        "{e}"
    );
}
