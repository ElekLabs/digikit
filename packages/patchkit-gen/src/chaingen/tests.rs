use super::check_slots;

#[test]
fn a_device_and_its_chain_must_name_the_same_effect_places() {
    let device = ("devices/x.toml", "[limits]\nfx_slots = 3\nsend_slots = 2\n");
    check_slots(device, ("devices/x-chain.toml", 3, 2)).unwrap();
    for (total, send, key) in [(4, 2, "fx_slots is 3"), (3, 1, "send_slots is 2")] {
        let refused = check_slots(device, ("devices/x-chain.toml", total, send)).unwrap_err();
        let text = refused.to_string();
        assert!(text.contains(key), "{text}");
        assert!(text.contains("devices/x.toml") && text.contains("devices/x-chain.toml"));
    }
}
