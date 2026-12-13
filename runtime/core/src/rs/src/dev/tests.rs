use super::*;
use crate::platform::with_profile;
use dkrt_abi::platform::{DeviceProfile, Platform};
use dkrt_sdk::*;

#[test]
fn the_host_fixtures_object_is_valid_and_has_every_capability() {
    assert!(valid());
    assert!(has_dsp() && has_store() && has_sdhc() && safe_key() == Some(19));
    assert!(is_dyn_type(16) && is_dyn_type(23) && !is_dyn_type(15) && !is_dyn_type(24));
    // the fixture's object and the profile the host tests run as are one device
    let p = dkrt_abi::profiles::DT2;
    assert_eq!((p.ddr_base, p.ddr_bytes, p.keep_base, p.dyn_type_first, p.dyn_types), (ddr_base(), ddr_bytes(), keep_base(), dyn_type_first(), dyn_types()));
    assert_eq!((tracks(), key_codes()), (16, [0; dkrt_abi::platform::KEY_SLOTS]));
}

#[test]
fn an_object_the_runtime_cannot_read_is_not_valid() {
    let good = unsafe { core::ptr::read(addr_of!(dkrt_dev)) };
    assert!(check(&good));
    let bad = |f: &dyn Fn(&mut DkrtDevice)| {
        let mut o = unsafe { core::ptr::read(addr_of!(dkrt_dev)) };
        f(&mut o);
        check(&o)
    };
    assert!(!bad(&|o| o.magic ^= 1));
    assert!(!bad(&|o| o.version += 1));
    assert!(!bad(&|o| o.size -= 4));
    // the machine rows are a table of MACHINE_ROWS: a count of 0 (no DSP) or exactly that
    assert!(!bad(&|o| o.dyn_types = MACHINE_ROWS as u32 - 1));
    assert!(!bad(&|o| o.dyn_types = MACHINE_ROWS as u32 + 1));
    assert!(bad(&|o| {
        o.dyn_types = 0;
        o.caps &= !DEV_HAS_DSP;
    }));
    // the peer-CPU device: run-time machine types and no DSP capability bit is a valid object (its store and every other capability depend on it)
    assert!(bad(&|o| {
        o.caps &= !DEV_HAS_DSP;
    }));
}

#[test]
fn the_object_of_every_device_profile_is_valid() {
    for p in dkrt_abi::profiles::ALL {
        let mut o = unsafe { core::ptr::read(addr_of!(dkrt_dev)) };
        o.dyn_types = p.dyn_types;
        o.caps = [(p.has_dsp, DEV_HAS_DSP), (p.has_store, DEV_HAS_STORE), (p.has_sdhc, DEV_HAS_SDHC)].iter().fold(0, |c, (on, bit)| if *on { c | bit } else { c });
        assert!(check(&o), "the object of a profile with {} run-time types, dsp {}, store {}", p.dyn_types, p.has_dsp, p.has_store);
    }
}

/// The first device file's profile with some facts changed: a device that lacks a capability.
fn device(f: impl FnOnce(&mut DeviceProfile)) -> DeviceProfile {
    let mut p = dkrt_abi::profiles::DT2;
    f(&mut p);
    p
}

#[test]
fn without_the_safe_key_capability_no_key_starts_safe_mode() {
    with_profile(device(|p| p.safe_key = None), || assert_eq!(crate::platform::PLATFORM.safe_key(), None));
    assert_eq!(crate::platform::PLATFORM.safe_key(), Some(19));
}

#[test]
fn without_a_dsp_there_is_no_dsp_area_no_machine_rows_and_no_block_clock() {
    // the health report walks the arena of the runtime state, which a test of the test lock may have up
    let _g = crate::fake_platform::test_arena::TestArena::lock();
    // (the fixture has no store area, so its health runs without the store: `store_total` would be the area's size)
    with_profile(device(|p| {
        p.has_dsp = false;
        p.has_store = false;
        p.dyn_types = 0;
        p.dsp_block_cycles = 0;
    }), || unsafe {
        assert_eq!(crate::package::dsp::area_bytes(), 0);
        assert_eq!(crate::health::dkrt_blocks(), 0);
        let mut h: DkrtHealth = core::mem::zeroed();
        crate::health::dkrt_health_light(&mut h, false);
        assert!(h.flags & HEALTH_NO_DSP != 0 && h.flags & HEALTH_DSP == 0);
        assert_eq!((h.dsp_area_total, h.dsp_area_free, h.dsp_area_largest), (0, 0, 0));
    });
    // with a DSP the fixture's area is there and the flag is clear
    with_profile(device(|p| p.has_store = false), || unsafe {
        assert_ne!(crate::package::dsp::area_bytes(), 0);
        let mut h: DkrtHealth = core::mem::zeroed();
        crate::health::dkrt_health_light(&mut h, false);
        assert!(h.flags & HEALTH_NO_DSP == 0);
    });
}

#[test]
fn without_a_store_every_store_call_answers_not_found_and_nothing_is_written() {
    // the health report walks the arena of the runtime state, which a test of the test lock may have up
    let _g = crate::fake_platform::test_arena::TestArena::lock();
    with_profile(device(|p| p.has_store = false), || unsafe {
        assert_eq!(crate::card::state(), CARD_TOO_SMALL);
        assert!(matches!(crate::store::open(), Err(E_NOT_FOUND)));
        assert_eq!(crate::store::read_sector(0, core::ptr::null_mut()), E_NOT_FOUND);
        // a card write is refused: the card never counts as ours
        assert!(!crate::card::writable());
        let mut h: DkrtHealth = core::mem::zeroed();
        crate::health::dkrt_health_light(&mut h, false);
        assert_eq!(h.store_total, 0);
    });
}

#[test]
fn without_an_sdhc_controller_the_card_is_never_busy() {
    with_profile(device(|p| p.has_sdhc = false), || assert!(!unsafe { crate::api::card_busy() }));
}
