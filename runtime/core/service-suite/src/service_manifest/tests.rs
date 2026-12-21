use super::*;

const DEMO: &str = r#"
[module]
id = "test/demo"
version = "0.9.0"
name = "demo service"
category = "core"
role = "service"
service = "demo"
callback_order = 400
type = "raw"
author = "digikit"
status = "experimental"
summary = "s"
requires = []
conflicts = []

[targets]
"dt2-1.17" = "experimental"
"dn2-1.12" = "experimental"

[[service.record]]
name = "demo_item"
kind = 1
len = 80
generic = true
claims = { rows = 1 }

[[service.resource]]
name = "rows"
title = "demo rows"
limit = "table:demo_rows"
limit_kind = "format"
label = "ROWS"
unit = "rows"

[[export]]
name = "dk_service_query_v1"

[[hook]]
name = "cf.demo.hook.wave_name"
entry = "demo_entry"
"#;

/// The devices come from `[targets]` through the profiles, and the pools name their platform table.
#[test]
fn the_targets_kinds_pools_and_hooks_are_read_from_the_manifest() {
    let m = ServiceManifest::parse(DEMO).expect("reads");
    assert_eq!(m.name(), "demo");
    let mut named: Vec<u32> = m
        .devices()
        .iter()
        .map(|id| ALL.iter().find(|p| p.id == *id).unwrap().name)
        .collect();
    named.sort();
    assert_eq!(
        named,
        [u32::from_be_bytes(*b"dn2\0"), u32::from_be_bytes(*b"dt2\0")]
    );
    assert_eq!(m.kinds(), [(1, 80)]);
    assert_eq!(
        m.pools(),
        [Pool {
            name: "rows".into(),
            table: Some("demo_rows".into())
        }]
    );
    assert_eq!(m.hooks(), ["cf.demo.hook.wave_name"]);
}

/// A target that has no device profile is refused, so a typo cannot drop a device from the run.
#[test]
fn a_target_without_a_profile_is_refused() {
    let text = DEMO.replace("\"dn2-1.12\"", "\"zz9-1.0\"");
    let e = ServiceManifest::parse(&text).unwrap_err();
    assert!(e.contains("zz9"), "{e}");
}
