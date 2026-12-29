use super::*;
use crate::dko::{DkoReloc, DkoSection, DkoSymbol};
use std::path::PathBuf;

fn object() -> Dko {
    Dko {
        format: 1,
        arch: "cf".into(),
        toolchain: BTreeMap::new(),
        sections: vec![DkoSection {
            name: ".text.@aa".into(),
            kind: "text".into(),
            align: 2,
            size: 2,
            hex: "4e75".into(),
        }],
        symbols: vec![
            DkoSymbol {
                name: ".sec..text.@aa".into(),
                section: Some(".text.@aa".into()),
                value: 0,
                global: false,
                size: 0,
            },
            DkoSymbol {
                name: "dk_exported".into(),
                section: Some(".text.@aa".into()),
                value: 0,
                global: true,
                size: 0,
            },
        ],
        relocs: vec![DkoReloc {
            section: ".text.@aa".into(),
            offset: 0,
            rtype: "cf.32".into(),
            symbol: ".sec..text.@aa".into(),
            addend: 0,
        }],
    }
}

fn names() -> Names {
    Names::new(BTreeMap::from([(
        ".text.@aa".into(),
        ".text._RNvCs1_3foo3bar".into(),
    )]))
}

#[test]
fn named_gives_back_the_compiler_names_and_keeps_exports() {
    let o = object().named(&names());
    assert_eq!(o.sections[0].name, ".text._RNvCs1_3foo3bar");
    assert_eq!(o.symbols[0].name, ".sec..text._RNvCs1_3foo3bar");
    assert_eq!(o.symbols[1].name, "dk_exported");
    assert_eq!(o.relocs[0].section, ".text._RNvCs1_3foo3bar");
    assert_eq!(o.relocs[0].symbol, ".sec..text._RNvCs1_3foo3bar");
    assert_eq!(o.sections[0].hex, "4e75");
}

#[test]
fn a_table_that_holds_none_of_the_names_changes_nothing() {
    assert_eq!(object().named(&Names::new(BTreeMap::new())), object());
}

#[test]
fn the_sidecar_round_trips_and_names_its_object() {
    let n = names();
    let text = serde_json::to_string(&n).unwrap();
    assert_eq!(Names::parse(&text).unwrap(), n);
    assert!(Names::parse("{\"format\":\"other\"}").is_err());
    assert_eq!(
        names_path(Path::new("a/build/x.dko.json")).unwrap(),
        Path::new("a/build/x.dko.names.json")
    );
    assert!(names_path(Path::new("a/x.json")).is_none());
}

/// An object file and its names in a new directory.
fn on_disk(tag: &str, names: Option<Names>, object_text: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dko-names-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("x.dko.json");
    std::fs::write(&file, object_text).unwrap();
    if let Some(n) = names {
        std::fs::write(
            names_path(&file).unwrap(),
            serde_json::to_string(&n).unwrap(),
        )
        .unwrap();
    }
    file
}

#[test]
fn names_are_read_only_for_the_object_they_were_made_for() {
    let text = "{\"sections\":[\".text.@aa\"]}";
    let mine = on_disk("mine", Some(names().tied_to(text)), text);
    assert_eq!(Names::read(&mine), Some(names().tied_to(text)));
    // the object was built again: its old names do not name it
    let other = on_disk("other", Some(names().tied_to("another build")), text);
    assert_eq!(Names::read(&other), None);
    // an object that was never canonical has none, and nothing to say
    let plain = on_disk("plain", None, "{\"sections\":[]}");
    assert_eq!(Names::read(&plain), None);
}
