use super::*;

#[test]
fn the_effect_places_are_the_numbers_of_the_chain_file() {
    let text = crate::devdata::DEVICE_FILES
        .iter()
        .find(|(n, _)| *n == "digitakt-ii-chain.toml")
        .unwrap()
        .1;
    let edited = text.replace("total = 3", "total = 4");
    assert_eq!(
        chain_numbers(&edited).unwrap(),
        [("fx_slots", 4), ("send_slots", 2)]
    );
}

#[test]
fn a_device_file_that_writes_a_chain_number_is_refused() {
    let mut numbers = std::collections::BTreeMap::from([("fx_slots".to_string(), 3)]);
    let e = crate::devdata::add_chain_numbers("digitakt-ii.toml", "dt2", &mut numbers)
        .unwrap_err()
        .0;
    assert!(
        e.contains("fx_slots") && e.contains("digitakt-ii-chain.toml"),
        "{e}"
    );
}

#[test]
fn a_runtime_device_without_a_chain_file_is_refused() {
    let e = crate::devdata::add_chain_numbers("x.toml", "x", &mut Default::default())
        .unwrap_err()
        .0;
    assert!(
        e.contains("devices/x.toml (x)") && e.contains("chain file"),
        "{e}"
    );
}
