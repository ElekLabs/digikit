use super::*;
use std::fs;

#[test]
fn the_catalog_lists_machines_and_effects_without_building() {
    let checkout = tempfile::tempdir().unwrap();
    let root = checkout.path();
    for (id, name, kind) in [
        ("acme/a", "Zither", "machine"),
        ("acme/z", "Delay", "fx"),
        ("acme/tool", "Tool", "raw"),
        ("test/fixture", "Fixture", "machine"),
    ] {
        let (category, _) = id.split_once('/').unwrap();
        let module = root.join("modules").join(id);
        fs::create_dir_all(&module).unwrap();
        fs::write(
            module.join("module.toml"),
            format!(
                "[module]\nid = \"{id}\"\nname = \"{name}\"\ntype = \"{kind}\"\ncategory = \"{category}\"\n\
                 version = \"0.1.0\"\nauthor = \"{category}\"\nstatus = \"experimental\"\nsummary = \"A test module\"\n\
                 [[object]]\npath = \"absent.dko\"\nplace = \"example\"\nsources = [\"absent.c\"]\n"
            ),
        )
        .unwrap();
    }
    assert_eq!(
        modules(root).unwrap(),
        [
            DspQualityModule {
                id: "acme/z".into(),
                name: "Delay".into(),
            },
            DspQualityModule {
                id: "acme/a".into(),
                name: "Zither".into(),
            },
        ]
    );
}

#[test]
fn module_id_is_two_safe_components() {
    assert!(valid_module_id("acme/short-delay"));
    assert!(valid_module_id("acme/lfo_shapes_1"));
    for id in [
        "effect",
        "/effect",
        "acme/",
        "a/b/c",
        "../effect",
        "a/..",
        "--out/a",
        "a/b c",
        "a/é",
        "A/b",
        r"a\b/c",
    ] {
        assert!(!valid_module_id(id), "{id:?}");
    }
}
