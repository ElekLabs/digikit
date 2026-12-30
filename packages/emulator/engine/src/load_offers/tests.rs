use super::*;

#[test]
fn a_device_offers_the_runtime_and_the_dsp_choice_by_its_data() {
    let full = LoadOffers::from_device(true, "sharc", false);
    assert!((full.runtime, full.dsp_choice) == (true, true));
    // a peer CPU is a choice too; without a DSP or a peer there is none, and without [digikit] there is no runtime
    let peer = LoadOffers::from_device(false, "none", true);
    assert!((peer.runtime, peer.dsp_choice) == (false, true));
    let plain = LoadOffers::from_device(false, "none", false);
    assert!((plain.runtime, plain.dsp_choice) == (false, false));
}

/// Every firmware in `firmware/` is judged by its own device file: the runtime offer follows `[digikit]`, the DSP choice follows
/// the DSP or the peer CPU; an image that is no firmware offers everything.
#[test]
fn real_images_are_judged_by_their_device_file() {
    let registry = plusdrive_format::device_profile::Registry::load().unwrap();
    let mut judged = 0;
    for device in registry.devices() {
        let id = patchkit_firmware::devdata::identities()
            .iter()
            .find(|i| i.short == device.short)
            .unwrap();
        for file in device.firmwares.iter().filter_map(|f| f.filename.as_ref()) {
            let Ok(syx) = std::fs::read(format!("../../../firmware/{file}")) else {
                continue;
            };
            let offers = LoadOffers::of(&syx);
            assert_eq!(offers.runtime, id.runtime_target, "{file}");
            assert_eq!(
                offers.dsp_choice,
                id.capabilities.dsp == "sharc" || device.peer.is_some(),
                "{file}"
            );
            judged += 1;
        }
    }
    eprintln!("{judged} images judged");
    let garbage = LoadOffers::of(b"not firmware");
    assert!(garbage.runtime && garbage.dsp_choice);
}
