use super::*;

#[test]
fn a_manifest_string_names_its_anchors_also_inside_an_expression_and_as_a_pattern() {
    let named = tokens("image.u32(this) - cf.param.data.table + hook.cf.x.fn.tail");
    for name in ["cf.param.data.table", "hook.cf.x.fn.tail", "cf.x.fn"] {
        assert!(named.iter().any(|n| n == name), "{name}");
    }
    let pattern = "cf.param.sites.table.ref.*";
    assert_eq!(tokens(pattern), [pattern]);
    assert!(matches(pattern, "cf.param.sites.table.ref.12"));
    assert!(!matches(pattern, "cf.param.sites.table.bound.1"));
}
