use super::inside_store;

#[test]
fn a_path_outside_the_store_is_refused() {
    for name in [
        "",
        "/services/fx.dks",
        "../x",
        "services/../../x",
        "./x",
        "services//fx.dks",
        "a\\b",
        "c:x",
    ] {
        assert!(inside_store(name).is_err(), "{name:?}");
    }
    assert_eq!(inside_store("services/fx.dks"), Ok("services/fx.dks"));
}
