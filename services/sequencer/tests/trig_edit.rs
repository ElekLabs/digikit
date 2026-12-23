//! The trig edit through the exports of the service file, on the host: what a module's calls reach before the firmware does. The host has no firmware, so an edit that passes every check ends at the reader of the pattern
//! (`E_NOT_FOUND`, as a port without the fields does); the checks themselves, the masks and the tracks are tested over fakes in the crate (`sequencer/trigs/tests.rs`) and in the file (`builder/trigs/tests.rs`).
use dkrt_sdk::{E_CLAIMED, E_CONTRACT, E_FORMAT, E_NOT_FOUND, E_RANGE};
use dkrt_svc_sequencer::TracksFacet;
use dkrt_test_support::contract::locked;
use std::sync::atomic::Ordering;

// the core imports (`dkc_*`) of the service file, as host functions (this test links no runtime)
#[path = "../../../runtime/core/test-support/stubs/core_imports.rs"]
mod stubs;

#[cfg(not(feature = "as-service-file"))]
compile_error!("the service file is compiled into this test with the `as-service-file` feature on: without it the file's own unit tests join this binary and share its statics (they run once, in the file's own workspace)");

// the service file's source: its `service!` call is the one place that lists the exports
#[allow(clippy::missing_safety_doc)]
#[path = "../dks/src/lib.rs"]
pub mod file;
pub use file::{
    builder, device_tracks, passes, pattern, steps, transport, view_page, Owner, DK_SVC_OWNER,
};

type Device = device_tracks::DeviceTracks;

#[test]
fn a_module_reads_and_edits_through_its_handle_and_an_unowned_track_is_refused() {
    let _g = locked();
    stubs::DEVICE.store(Device::device_id(), Ordering::SeqCst);
    let map = dkrt_test_support::address_map::AddressMap::new();
    let _space = map.install();
    file::dk_svc_start().expect("start");
    stubs::RUNNING.store(1, Ordering::SeqCst);
    let mut handle: *mut u8 = std::ptr::null_mut();
    let set_step_5 = {
        let mut bytes = [0u8; 48];
        bytes[0] = 1 << 5;
        bytes
    };
    let mut state = [0u8; 32];
    // SAFETY: the context is only compared; the buffers are the sizes the calls name
    unsafe {
        assert_eq!(
            builder::dk_sequencer_open(std::ptr::null_mut(), &mut handle),
            0
        );
        assert_eq!(
            builder::dk_sequencer_edit_trigs(handle, 1, set_step_5.as_ptr()),
            E_CLAIMED,
            "no claim yet"
        );
        assert_eq!(builder::dk_sequencer_shape_claim(handle, 1 << 1), 0);
        assert_eq!(
            builder::dk_sequencer_edit_trigs(handle, 1, std::ptr::null()),
            E_FORMAT
        );
        assert_eq!(
            builder::dk_sequencer_edit_trigs(handle, Device::count(), set_step_5.as_ptr()),
            E_RANGE
        );
        assert_eq!(
            builder::dk_sequencer_edit_trigs(handle, 1, set_step_5.as_ptr()),
            E_NOT_FOUND,
            "the host has no pattern to read the length from"
        );
        assert_eq!(
            builder::dk_sequencer_trigs(handle, 1, state.as_mut_ptr()),
            E_NOT_FOUND
        );
        assert_eq!(
            builder::dk_sequencer_trigs(handle, 1, std::ptr::null_mut()),
            E_CONTRACT
        );
    }
    file::dk_svc_stop();
    stubs::RUNNING.store(0, Ordering::SeqCst);
    stubs::DEVICE.store(0, Ordering::SeqCst);
}
