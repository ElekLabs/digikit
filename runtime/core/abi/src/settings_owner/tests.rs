use super::*;

fn spelled(owner: Owner, key: &[u8]) -> Option<std::vec::Vec<u8>> {
    let mut out = [0u8; KEY_MAX];
    owner.stored_key(key, &mut out).map(|n| out[..n].to_vec())
}

#[test]
fn a_module_key_is_spelled_as_the_runtime_spells_it_today() {
    assert_eq!(
        spelled(Owner::module(b"test/m"), b"k"),
        Some(b"test/m/k".to_vec())
    );
    assert_eq!(spelled(Owner::module(b"test/m"), b"a/b"), None);
    assert_eq!(spelled(Owner::module(b"test/m"), b"a..b"), None);
    assert_eq!(spelled(Owner::module(b"test/m"), b""), None);
}

#[test]
fn a_service_key_is_its_prefix_and_the_key() {
    assert_eq!(
        spelled(Owner::service(b""), b"lfo.shapes"),
        Some(b"lfo.shapes".to_vec())
    );
    assert_eq!(
        spelled(Owner::service(b"fx."), b"route"),
        Some(b"fx.route".to_vec())
    );
    assert_eq!(spelled(Owner::service(b""), &[b'x'; KEY_MAX + 1]), None);
}

#[test]
fn the_bindings_cannot_collide_with_a_module_or_a_service() {
    assert_eq!(
        spelled(Owner::bindings(), b"hash1"),
        Some(b"~b/hash1".to_vec())
    );
    assert_eq!(spelled(Owner::module(b"~b"), b"hash1"), None);
    assert_eq!(spelled(Owner::service(b"~b/"), b"hash1"), None);
    assert_eq!(spelled(Owner::service(b""), b"~b/x"), None);
}

#[test]
fn only_a_service_has_no_project_scope() {
    assert!(Owner::module(b"m").allows(Scope::Project));
    assert!(Owner::bindings().allows(Scope::Project));
    assert!(!Owner::service(b"").allows(Scope::Project));
    assert!(Owner::service(b"").allows(Scope::Device));
    assert_eq!(Owner::service(b"").project_id(), None);
}
