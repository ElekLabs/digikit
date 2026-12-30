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
limit = "device:page_rows"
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
            limit: Limit::Table("page_rows".into()),
            max: false,
            draws_from: None,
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

/// Two targets of one device (`dn2-1.11` and `dn2-1.12`) are one device, so a case runs once on it.
#[test]
fn two_firmware_versions_of_one_device_are_one_device() {
    let text = DEMO.replace(
        "\"dn2-1.12\" = \"experimental\"",
        "\"dn2-1.12\" = \"experimental\"\n\"dn2-1.11\" = \"experimental\"",
    );
    let m = ServiceManifest::parse(&text).expect("reads");
    assert_eq!(m.devices().len(), 2, "{:?}", m.devices());
}

/// A pool says where its limit comes from, and a record what it claims.
#[test]
fn a_pool_has_the_source_of_its_limit_and_a_record_its_claims() {
    let text = DEMO.replace("limit = \"device:page_rows\"", "limit = 4");
    let m = ServiceManifest::parse(&text).expect("reads");
    assert_eq!(m.pools()[0].limit, Limit::Number(4));
    let text = DEMO.replace(
        "limit = \"device:page_rows\"",
        "limit = \"chain:slots.total\"",
    );
    let m = ServiceManifest::parse(&text).expect("reads");
    assert_eq!(m.pools()[0].limit, Limit::Profile("fx_slots".into()));
    assert_eq!(m.records()[0].claims, [("rows".to_string(), 1)]);
}

/// A hook declared for one device is one of that device's hooks only.
#[test]
fn a_hook_for_one_device_is_a_hook_of_that_device_only() {
    let text = DEMO.replace(
        "entry = \"demo_entry\"",
        "entry = \"demo_entry\"\ndevices = [\"dt2\"]\n[[hook]]\nname = \"cf.demo.hook.other\"\nentry = \"demo_other\"",
    );
    let m = ServiceManifest::parse(&text).expect("reads");
    let id = |n: &[u8; 4]| {
        ALL.iter()
            .find(|p| p.name == u32::from_be_bytes(*n))
            .unwrap()
            .id
    };
    assert_eq!(
        m.hooks_on(id(b"dt2\0")),
        ["cf.demo.hook.wave_name", "cf.demo.hook.other"]
    );
    assert_eq!(m.hooks_on(id(b"dn2\0")), ["cf.demo.hook.other"]);
}
