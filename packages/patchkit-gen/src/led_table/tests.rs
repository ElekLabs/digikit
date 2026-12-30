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

#[test]
fn a_key_has_its_panel_code_and_a_light_when_its_led_is_proven() {
    let keys = panel_keys("[[key]]\ncode = 28\nlabel = \"NO\"\n\n[[key]]\ncode = 25\nlabel = \"SETTINGS\"\nled = 6\nled_name = \"SETTINGS\"\n").unwrap();
    assert_eq!(keys.codes["NO"], 28);
    assert_eq!(keys.codes["SETTINGS"], 25);
    assert_eq!(keys.lit, ["SETTINGS"]);
}
