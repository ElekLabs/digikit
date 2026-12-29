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
    assert_eq!(order.recorded(LISTED).unwrap(), None);
}

#[test]
fn a_new_optional_import_is_recorded_behind_the_ones_that_have_a_place() {
    let declared = [
        ("dk_b", true),
        ("dk_a", true),
        ("dk_c", true),
        ("dk_0", false),
    ];
    let order = ImportOrder::new(LISTED, declared).unwrap();
    let written = order.recorded(LISTED).unwrap().unwrap();
    assert_eq!(
        written,
        "# head\norder = [\n    \"dk_b\",\n    \"dk_a\",\n    \"dk_c\",\n]\n"
    );
    let again = ImportOrder::new(&written, declared).unwrap();
    assert_eq!(again.recorded(&written).unwrap(), None);
}
