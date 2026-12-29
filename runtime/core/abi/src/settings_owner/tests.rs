use super::*;
use std::collections::BTreeMap;
use std::vec::Vec;

fn spelled(owner: Owner, key: &[u8]) -> Option<Vec<u8>> {
    let mut out = [0u8; KEY_MAX];
    owner.stored_key(key, &mut out).map(|n| out[..n].to_vec())
}

#[test]
fn a_module_key_is_spelled_as_the_runtime_spells_it_today() {
    assert_eq!(
        spelled(Owner::module(b"test/m"), b"k"),
        Some(b"test/m/k".to_vec())
    );
    for bad in [&b"a/b"[..], b"a..b", b""] {
        assert_eq!(spelled(Owner::module(b"test/m"), bad), None);
    }
}

#[test]
fn a_service_key_is_its_name_a_dot_and_the_key() {
    let lfo = Owner::service(b"lfo");
    assert_eq!(spelled(lfo, b"shapes"), Some(b"lfo.shapes".to_vec()));
    assert_eq!(spelled(lfo, b"a.b"), Some(b"lfo.a.b".to_vec()));
    assert_eq!(spelled(lfo, b"a/b"), None);
    assert_eq!(spelled(lfo, b""), None);
    assert_eq!(spelled(lfo, b"has space"), None);
    assert_eq!(spelled(lfo, &[b'x'; KEY_MAX]), None);
    for name in [&b""[..], b"a.b", b"a/b", b"~x"] {
        assert_eq!(spelled(Owner::service(name), b"k"), None, "{name:?}");
    }
}

#[test]
fn a_reserved_owner_has_a_key_with_slashes_and_the_fx_one_drops_its_mark_on_the_device() {
    let fx = Owner::FX;
    assert_eq!(
        spelled(fx, b"route/test/a"),
        Some(b"fx/route/test/a".to_vec())
    );
    assert_eq!(fx.project_id(), Some(&b"~fx"[..]));
    assert_eq!(spelled(Owner::BINDINGS, b"a/b"), Some(b"~b/a/b".to_vec()));
    // the longer project spelling sets the limit for both scopes
    assert_eq!(spelled(fx, &[b'k'; KEY_MAX - 3]), None);
    assert_eq!(spelled(Owner::module(b"~fx"), b"k"), None);
}

#[test]
fn a_reserved_owners_key_holds_any_module_id_and_a_modules_key_holds_no_two_dots() {
    assert_eq!(
        spelled(Owner::FX, b"send/em/lo..fi"),
        Some(b"fx/send/em/lo..fi".to_vec())
    );
    assert_eq!(spelled(Owner::FX, b""), None);
    assert_eq!(spelled(Owner::FX, b"has space"), None);
    assert_eq!(spelled(Owner::module(b"em/lo..fi"), b"a..b"), None);
    assert_eq!(
        spelled(Owner::module(b"em/lo..fi"), b"k"),
        Some(b"em/lo..fi/k".to_vec())
    );
}

#[test]
fn a_project_id_names_a_module_or_a_known_reserved_owner() {
    assert_eq!(Owner::filed(b"test/m"), Some(Owner::module(b"test/m")));
    assert_eq!(Owner::filed(b"~fx"), Some(Owner::FX));
    assert_eq!(Owner::filed(b"~b"), Some(Owner::BINDINGS));
    assert_eq!(Owner::filed(b"~new"), None);
}

#[test]
fn a_record_of_an_unknown_kind_owns_nothing() {
    for owner in [Owner::of(9, b"m"), Owner::of(RESERVED, b"~new")] {
        assert!(!owner.allows(Scope::Device) && !owner.allows(Scope::Project));
        assert_eq!(owner.project_id(), None);
        assert_eq!(spelled(owner, b"k"), None);
    }
}

/// The runtime keeps its fault record under a key of its own. A module's key holds no `/`, so the only module that could spell it is the one of the part before the last `/`.
#[test]
fn no_module_name_spells_the_runtimes_fault_record() {
    let fault = dkrt_sdk::fault::KEY;
    let at = fault.iter().rposition(|c| *c == b'/').unwrap();
    let (id, key) = (&fault[..at], &fault[at + 1..]);
    assert_eq!(spelled(Owner::module(id), key), Some(fault.to_vec()));
    assert!(!dkheader::valid_module_name(id));
}

/// Owners of every kind with keys made to meet: in each store no two (owner, key) pairs spell one stored key. The module ids have one, two and three parts, and only the ones a
/// module can have are owners (`dkheader::valid_module_name`): `fx/route/em` with the key `x` would spell the route of the effect `em/x`. The FX routing's keys are the ones its
/// service writes, `route/<id>` and `send/<id>`; it takes any key, so it is tried with the others' too.
#[test]
fn no_two_owners_spell_one_stored_key_in_either_store() {
    const IDS: [&[u8]; 13] = [
        b"dk",
        b"test/m",
        b"fx",
        b"lfo",
        b"em/x",
        b"em/lo..fi",
        b"em/a/b",
        b"fx/route",
        b"fx/send",
        b"fx/route/em",
        b"fx/send/em",
        b"a.b/c",
        b"lfo.x/y",
    ];
    const SERVICES: [&[u8]; 6] = [b"lfo", b"fx", b"route", b"test", b"fx/route", b"~b"];
    const KEYS: [&[u8]; 8] = [
        b"x",
        b"shapes",
        b"x.y",
        b"x/y",
        b"a/b/c",
        b"route/x",
        b"fx/route/x",
        b"~b/x",
    ];
    let modules = || IDS.into_iter().filter(|id| dkheader::valid_module_name(id));
    let mut cases: Vec<(Owner, Vec<u8>)> = Vec::new();
    for key in KEYS {
        cases.push((Owner::BINDINGS, key.to_vec()));
        cases.extend(modules().map(|id| (Owner::module(id), key.to_vec())));
        cases.extend(SERVICES.iter().map(|n| (Owner::service(n), key.to_vec())));
    }
    cases.extend(KEYS.iter().map(|k| (Owner::FX, k.to_vec())));
    for id in modules() {
        cases.push((Owner::FX, [&b"route/"[..], id].concat()));
        cases.push((Owner::FX, [&b"send/"[..], id].concat()));
    }
    let mut device = BTreeMap::new();
    let mut project = BTreeMap::new();
    for (owner, key) in &cases {
        let Some(stored) = spelled(*owner, key) else {
            continue;
        };
        let case = (*owner, key.clone());
        assert_eq!(
            device.insert(stored.clone(), case.clone()),
            None,
            "device: {stored:?}"
        );
        if let Some(id) = owner.project_id() {
            let filed = [id, b"/", key].concat();
            assert_eq!(
                project.insert(filed.clone(), case),
                None,
                "project: {filed:?}"
            );
        }
    }
    assert!(
        device.len() > 55,
        "the cases reach the rules: {}",
        device.len()
    );
}
