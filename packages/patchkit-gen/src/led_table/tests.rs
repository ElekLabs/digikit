use super::*;

const TABLE: &str = r#"
[[key]]
label = "NO"
led = 13
led_name = "NO"

[[key]]
label = "YES"
"#;

#[test]
fn the_id_is_the_index_of_the_named_led_plus_one() {
    assert_eq!(led_id(TABLE, "NO").unwrap(), 14);
}

#[test]
fn a_table_with_no_proven_led_has_no_id() {
    assert_eq!(led_id("[[key]]\nlabel = \"NO\"", "NO").unwrap(), 0);
}
