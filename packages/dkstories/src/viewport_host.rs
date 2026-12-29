//! PROTOTYPE (lane/xfade-look): the `dk_sample_viewport_*` imports for the SHOT page story.
use dkcontrols::viewport_abi;

#[no_mangle]
pub unsafe extern "C" fn dk_sample_viewport_init(vp: *mut u8) -> i32 {
    viewport_abi::init(vp)
}
#[no_mangle]
pub unsafe extern "C" fn dk_sample_viewport_enter(vp: *mut u8, input: *const u8) -> i32 {
    viewport_abi::enter(vp, input)
}
#[no_mangle]
pub unsafe extern "C" fn dk_sample_viewport_sync(vp: *mut u8, input: *const u8, out: *mut u8) -> i32 {
    viewport_abi::sync(vp, input, out)
}
#[no_mangle]
pub unsafe extern "C" fn dk_sample_viewport_zoom(vp: *mut u8, delta: i32) -> i32 {
    viewport_abi::zoom(vp, delta)
}
#[no_mangle]
pub extern "C" fn dk_frame_window_frame_of_word(frames: u32, word: u32) -> u32 {
    viewport_abi::frame_of_word(frames, word)
}
