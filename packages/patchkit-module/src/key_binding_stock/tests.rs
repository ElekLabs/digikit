use super::*;

const KEYS: &str = r#"
[[group]]
name = "track"
keys = ["TRIG 1", "TRIG 2", "TRIG 3"]

[[combo]]
hold = ["NO"]
press = "TRIG 2"
action = "does a thing"
context = "global"

[[combo]]
hold = ["UP"]
press = "group:track"
action = "page thing"
context = "page:FX"
"#;

const NO: u16 = 12;
const UP: u16 = 11;
const TRK: u16 = 16;
const PAGE: u16 = 22;
const GROUP_TRACK: u16 = 0x101;

fn stock() -> StockKeys {
    StockKeys::from_texts(&[("da", 1, KEYS), ("nogroup", 2, "")]).unwrap()
}

fn binding(hold: u16, press: u16) -> BindingKeys {
    BindingKeys::new("Solo track", hold, press)
}

fn warnings(devices: &[&str], b: BindingKeys) -> Result<Vec<String>> {
    let devices: Vec<String> = devices.iter().map(|d| d.to_string()).collect();
    KeyBindingStock::new(&stock()).warnings("t/m", &devices, &[b])
}

#[test]
fn a_binding_that_takes_a_stock_combination_is_a_warning_with_its_weight() {
    // NO + a key group that holds TRIG 2: the global combination of NO + TRIG 2
    let w = warnings(&["da"], binding(NO, GROUP_TRACK)).unwrap();
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(
        w[0].contains("takes a global stock combination") && w[0].contains("does a thing"),
        "{w:?}"
    );
    // UP + the group: a combination of one page
    let w = warnings(&["da"], binding(UP, GROUP_TRACK)).unwrap();
    assert!(
        w[0].contains("of a view") && w[0].contains("page:FX"),
        "{w:?}"
    );
}

#[test]
fn a_binding_that_takes_nothing_stock_has_no_warning() {
    assert!(warnings(&["da"], binding(TRK, PAGE)).unwrap().is_empty());
}

#[test]
fn a_key_group_a_targeted_device_lacks_is_an_error() {
    let e = warnings(&["nogroup"], binding(NO, GROUP_TRACK)).unwrap_err();
    assert!(e.0.contains("keys file has no such group"), "{}", e.0);
}

#[test]
fn a_hold_key_inside_the_press_group_is_an_error() {
    // TRIG1 is key 25 and belongs to the group
    let e = warnings(&["da"], binding(25, GROUP_TRACK)).unwrap_err();
    assert!(e.0.contains("inside the press range"), "{}", e.0);
}

#[test]
fn a_key_group_whose_keys_are_not_consecutive_logical_keys_is_an_error() {
    // TRIG 1 and TRIG 3 skip TRIG 2: a press range is first key and count, so the gap would be taken
    let gap = "[[group]]\nname = \"track\"\nkeys = [\"TRIG 1\", \"TRIG 3\"]\n";
    let stock = StockKeys::from_texts(&[("gap", 1, gap)]).unwrap();
    let devices = vec!["gap".to_string()];
    let e = KeyBindingStock::new(&stock)
        .warnings("t/m", &devices, &[binding(NO, GROUP_TRACK)])
        .unwrap_err();
    assert!(e.0.contains("not consecutive"), "{}", e.0);
}

fn check(devices: &[&str], bindings: &[BindingKeys]) -> Result<()> {
    let devices: Vec<String> = devices.iter().map(|d| d.to_string()).collect();
    KeyBindingStock::new(&stock()).check(&devices, bindings)
}

#[test]
fn two_bindings_of_one_module_with_overlapping_keys_under_one_hold_key_are_refused() {
    // TRK + the group (TRIG 1 to 3) and TRK + TRIG 2: the second key is in the group
    let e = check(
        &["da"],
        &[
            BindingKeys::new("Solo", TRK, GROUP_TRACK),
            BindingKeys::new("Mute", TRK, 26),
        ],
    )
    .unwrap_err();
    assert!(
        e.0.contains("\"Solo\"") && e.0.contains("\"Mute\"") && e.0.contains("overlapping"),
        "{}",
        e.0
    );
}

#[test]
fn a_key_group_with_more_keys_than_a_numbered_action_has_numbers_is_refused() {
    let group = |count| BindingKeys::new("Set", TRK, GROUP_TRACK).numbered(count);
    // the group has 3 keys; 0 and 1 are a plain action
    for count in [0, 1, 3, 16] {
        check(&["da"], &[group(count)]).unwrap();
    }
    let e = check(&["da"], &[group(2)]).unwrap_err();
    assert!(
        e.0.contains("\"Set\"") && e.0.contains("2 numbers"),
        "{}",
        e.0
    );
}

#[test]
fn bindings_that_share_no_key_or_no_hold_key_pass_the_check() {
    // another hold key, and another press key under the same hold key
    check(
        &["da"],
        &[
            BindingKeys::new("Solo", TRK, GROUP_TRACK),
            BindingKeys::new("Mute", PAGE, GROUP_TRACK),
            BindingKeys::new("Page", TRK, PAGE),
        ],
    )
    .unwrap();
}

#[test]
fn the_check_keeps_the_rules_of_the_keys_of_a_device() {
    assert!(check(&["nogroup"], &[binding(NO, GROUP_TRACK)]).is_err());
    assert!(check(&["da"], &[binding(25, GROUP_TRACK)]).is_err());
}
