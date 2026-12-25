use super::valid_module_name;

#[test]
fn no_module_has_the_author_fx() {
    assert!(!valid_module_name(b"fx/gain"));
    assert!(!valid_module_name(b"fx/route/x"));
    for name in [&b"fx"[..], b"fxx/gain", b"em/fx", b"em/lo..fi"] {
        assert!(valid_module_name(name), "{name:?}");
    }
}
