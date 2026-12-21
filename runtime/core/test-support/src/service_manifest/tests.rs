use super::*;

const LFO: &str = r#"
[module]
id = "core/services/lfo"
version = "0.9.0"
name = "lfo service"
category = "core"
role = "service"
service = "lfo"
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
name = "lfo_shape"
kind = 1
len = 80
generic = true
claims = { shapes = 1 }

[[service.resource]]
name = "shapes"
title = "LFO shapes"
limit = "table:lfo_waves"
limit_kind = "format"
label = "LFO"
unit = "shapes"

[[hook]]
name = "cf.lfo.hook.wave_name"
entry = "lfo_ui_name4"
"#;

/// The devices come from `[targets]` through the profiles, and the pools name their platform table.
#[test]
fn the_targets_kinds_pools_and_hooks_are_read_from_the_manifest() {
    let m = ServiceManifest::parse(LFO).expect("reads");
    assert_eq!(m.name(), "lfo");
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
            name: "shapes".into(),
            table: Some("lfo_waves".into())
        }]
    );
    assert_eq!(m.hooks(), ["cf.lfo.hook.wave_name"]);
}

/// A target that has no device profile is refused, so a typo cannot drop a device from the run.
#[test]
fn a_target_without_a_profile_is_refused() {
    let text = LFO.replace("\"dn2-1.12\"", "\"zz9-1.0\"");
    let e = ServiceManifest::parse(&text).unwrap_err();
    assert!(e.contains("zz9"), "{e}");
}
