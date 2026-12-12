use super::BindingLayers;
use crate::key_pair::KeyPair;
use crate::key_range::KeyRange;

#[test]
fn with_the_module_default_alone_an_action_has_the_keys_its_module_declares() {
    let declared = KeyPair::new(12, KeyRange::new(25, 16));
    assert_eq!(BindingLayers::new().resolve(0x1234, declared), declared);
}

#[test]
fn the_module_default_layer_picks_the_entry_of_the_device_it_runs_on() {
    use super::DefaultKeys;
    // 16 track keys on device 1, 12 on device 3, the same hold key; entry 4 is unused
    let entries = [
        DefaultKeys::new(1, 12, 25, 16),
        DefaultKeys::new(3, 12, 25, 12),
        DefaultKeys::new(0, 0, 0, 0),
    ];
    let layers = BindingLayers::new();
    assert_eq!(
        layers.module_default(1, &entries),
        Some(KeyPair::new(12, KeyRange::new(25, 16)))
    );
    assert_eq!(
        layers.module_default(3, &entries),
        Some(KeyPair::new(12, KeyRange::new(25, 12)))
    );
}

#[test]
fn a_device_with_no_entry_gets_no_keys_and_an_unused_entry_matches_no_device() {
    use super::DefaultKeys;
    let entries = [
        DefaultKeys::new(1, 12, 25, 16),
        DefaultKeys::new(0, 5, 6, 7),
    ];
    let layers = BindingLayers::new();
    assert_eq!(layers.module_default(2, &entries), None);
    assert_eq!(layers.module_default(0, &entries), None);
    assert_eq!(layers.module_default(1, &[]), None);
}
