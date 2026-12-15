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
