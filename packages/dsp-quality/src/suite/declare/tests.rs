use super::described;

#[test]
fn a_module_that_does_not_load_is_declared_with_why() {
    let declared = described("a/b", "dn2", false, None, Err("no build".into()));
    let json = serde_json::to_value(declared).unwrap();
    assert_eq!(
        (&json["error"], &json["parameters"]),
        (&"no build".into(), &serde_json::json!([]))
    );
}
