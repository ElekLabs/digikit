//! The grid's LED hook of the service file, on the host: the Rust function the relay stub calls, over a shape claim and a step mask made through the exports. The decision is a unit test of the crate
//! (`src/leds/trig_led/tests.rs`); this is the frame the hook reads and the word it writes.
use dkrt_abi::site_frame::{CONTINUE, FRAME_BYTES};
use dkrt_svc_sequencer::MASK_BYTES;
use dkrt_test_support::contract::locked;
use std::sync::atomic::Ordering;

// the core imports (`dkc_*`) of the service file, as host functions (this test links no runtime)
#[path = "../../../runtime/core/test-support/stubs/core_imports.rs"]
mod stubs;

#[cfg(not(feature = "as-service-file"))]
compile_error!("the service file is compiled into this test with the `as-service-file` feature on: without it the file's own unit tests join this binary and share its statics (they run once, in the file's own workspace)");

// the service file's source
#[allow(clippy::missing_safety_doc)]
#[path = "../dks/src/lib.rs"]
pub mod file;
// the file's own paths (`crate::Owner`, `crate::passes`) name the root of this test
pub use file::{device_profile, exports, firmware, Owner, DK_SVC_OWNER};

/// The grid's LED write as the relay hands it to the hook: D3 the track, D5 the step, the layer and the value on the site's stack. Returns the relay word and the value word afterwards.
fn led_write(track: u32, step: u32, layer: u32, value: u32) -> (u32, u32) {
    let mut f = vec![0u32; FRAME_BYTES / 4];
    f[3] = track;
    f[5] = step;
    f.extend([0, layer, value]);
    // SAFETY: the buffer is the frame of an LED write, with the loop's two stack words
    let word = unsafe { file::hooks::grid_trig_led(f.as_mut_ptr(), 0) };
    (word, *f.last().unwrap())
}

/// The hook answers `CONTINUE` always: the tail makes the setter call. It writes the device's rested value into the value word for a plain trig of a rested step and for nothing else, and a track with no mask keeps the stock values (the service's stop clears every mask).
#[test]
fn the_grid_hook_recolours_only_a_plain_trig_on_a_rested_step() {
    let _t = locked();
    let (plain, rested) = (
        device_profile::TRIG_LOOK.plain(),
        device_profile::TRIG_LOOK.rested(),
    );
    // host build: the pass counter reads 0, so the mask for pass 0 is the one that rules
    let mut mask = [0u8; MASK_BYTES];
    mask[0] = 1;
    stubs::DEVICE.store(device_profile::PROFILE.id, Ordering::SeqCst);
    let map = dkrt_test_support::address_map::AddressMap::new();
    let _space = map.install();
    file::dk_svc_start().expect("start");
    stubs::RUNNING.store(1, Ordering::SeqCst);
    let mut h: *mut u8 = std::ptr::null_mut();
    // SAFETY: the context is only compared; `h` is writable and `mask` is 16 bytes
    unsafe {
        assert_eq!(exports::dk_sequencer_open(std::ptr::null_mut(), &mut h), 0);
        assert_eq!(exports::dk_sequencer_shape_claim(h, 1 << 1), 0);
        assert_eq!(exports::dk_sequencer_shape_mask(h, 1, 0, mask.as_ptr()), 0);
    }
    assert_eq!(
        led_write(1, 5, 2, plain),
        (CONTINUE, rested),
        "a rested plain trig"
    );
    assert_eq!(
        led_write(1, 0, 2, plain),
        (CONTINUE, plain),
        "a step the mask plays"
    );
    assert_eq!(
        led_write(1, 5, 3, plain),
        (CONTINUE, plain),
        "another layer"
    );
    assert_eq!(led_write(1, 5, 2, 0x41), (CONTINUE, 0x41), "a muted trig");
    assert_eq!(
        led_write(2, 5, 2, plain),
        (CONTINUE, plain),
        "a track nobody shapes"
    );
    file::dk_svc_stop();
    assert_eq!(
        led_write(1, 5, 2, plain),
        (CONTINUE, plain),
        "no mask: stock"
    );
    stubs::RUNNING.store(0, Ordering::SeqCst);
    stubs::DEVICE.store(0, Ordering::SeqCst);
}
