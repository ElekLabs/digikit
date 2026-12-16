use super::*;

fn module(objects: &str) -> ModuleToml {
    toml::from_str(&format!(
        "[module]\nid = \"core/services/demo\"\nname = \"demo\"\ncategory = \"core\"\n{objects}"
    ))
    .unwrap()
}

const TWO: &str = "[[object]]\npath = \"build/main.dko.json\"\nsources = [\"Cargo.toml\"]\n[[object]]\npath = \"build/peer.dko.json\"\nsources = [\"Cargo.toml\"]\ndevices = [\"st\"]\n";

#[test]
fn a_device_gets_the_objects_that_are_not_restricted_away_from_it() {
    let m = module(TWO);
    let paths = |d| {
        lined(&m, d)
            .iter()
            .map(|o| o.path.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(paths(Some("dn2")), ["build/main.dko.json"]);
    assert_eq!(
        paths(Some("st")),
        ["build/main.dko.json", "build/peer.dko.json"]
    );
    assert_eq!(paths(None).len(), 2);
}
