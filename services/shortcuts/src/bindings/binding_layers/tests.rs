use super::BindingLayers;
use crate::key_pair::KeyPair;
use crate::key_range::KeyRange;

#[test]
fn with_the_module_default_alone_an_action_has_the_keys_its_module_declares() {
    let declared = KeyPair::new(12, KeyRange::new(25, 16));
    assert_eq!(BindingLayers::new().resolve(0x1234, declared), declared);
}
