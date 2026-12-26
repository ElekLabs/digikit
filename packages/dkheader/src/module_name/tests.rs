use super::valid_module_name;

#[test]
fn no_module_has_the_author_fx() {
    assert!(!valid_module_name(b"fx/gain"));
    assert!(!valid_module_name(b"fx/route/x"));
    for name in [&b"fxx"[..], b"fxx/gain", b"em/fx", b"em/lo..fi"] {
        assert!(valid_module_name(name), "{name:?}");
    }
}

#[test]
fn no_module_is_named_dk_or_fx() {
    assert!(!valid_module_name(b"dk"));
    assert!(!valid_module_name(b"fx"));
    for name in [&b"dkx"[..], b"d", b"dk/reverb", b"em/dk"] {
        assert!(valid_module_name(name), "{name:?}");
    }
}
