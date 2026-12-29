use super::*;

const LISTED: &str = "# head\norder = [\n    \"dk_b\",\n    \"dk_a\",\n]\n";

#[test]
fn the_list_comes_first_and_the_rest_follows_by_name_whatever_the_files_order() {
    let declared = [
        ("dk_d", false),
        ("dk_a", false),
        ("dk_c", false),
        ("dk_b", false),
    ];
    let order = ImportOrder::new(LISTED, declared).unwrap();
    assert_eq!(order.names(), ["dk_b", "dk_a", "dk_c", "dk_d"]);
    assert!(order.unrecorded_optional().is_empty());
}

#[test]
fn an_optional_import_without_a_recorded_place_is_named() {
    let declared = [("dk_b", true), ("dk_a", true), ("dk_c", true), ("dk_0", false)];
    let order = ImportOrder::new(LISTED, declared).unwrap();
    assert_eq!(order.unrecorded_optional(), ["dk_c"]);
}
