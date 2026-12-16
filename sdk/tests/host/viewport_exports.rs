//! The SDK's `dk_sample_viewport_*` calls for a host C test: the one Rust implementation (`packages/dkcontrols`) under the import names. The runtime's import table points at the same functions.
//! Built by the C test with `rustc --crate-type staticlib` over a `dkcontrols` rlib (see modules/machine/digikit/shot/tests/pages.hostc.test.ts).
#![no_std]

use dkcontrols::viewport_abi;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

/// The precompiled `core` names an unwinding personality; the build aborts on panic, so it never runs.
#[no_mangle]
pub extern "C" fn rust_eh_personality() {}

/// # Safety
/// As `dkcontrols::viewport_abi::sync`.
#[no_mangle]
pub unsafe extern "C" fn dk_sample_viewport_sync(vp: *mut u8, input: *const u8, out: *mut u8) {
    viewport_abi::sync(vp, input, out)
}

/// # Safety
/// As `dkcontrols::viewport_abi::zoom`.
#[no_mangle]
pub unsafe extern "C" fn dk_sample_viewport_zoom(vp: *mut u8, delta: i32) {
    viewport_abi::zoom(vp, delta)
}

#[no_mangle]
pub extern "C" fn dk_sample_viewport_frame(frames: u32, word: u32) -> u32 {
    viewport_abi::frame(frames, word)
}
