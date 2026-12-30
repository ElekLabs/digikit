//! The sample viewport's C calls as the runtime's imports (`dkcontrols::viewport_abi` is the one implementation): each call passes its status through and says a refusal once for its cause (the
//! `VIEWPORT_REFUSED` error event), so a page that draws every pass logs a bad state once, as the playhead does (`playhead::refused`). The UI task is the only caller.
use crate::package::resident::dlog;
use core::cell::Cell;
use dkcontrols::{viewport_abi, ViewportFault, ViewportFaults};
use dkrt_abi::ui_task::UiTask;

/// The calls, the `call` argument of the event.
const INIT: u32 = 1;
const ENTER: u32 = 2;
const SYNC: u32 = 3;
const ZOOM: u32 = 4;
const LOOP: u32 = 5;

/// The causes said so far (the UI task is the only caller).
static SAID: UiTask<Cell<ViewportFaults>> = UiTask::new(Cell::new(ViewportFaults::new()));

/// The fault a negative status stands for.
fn fault_of(status: i32) -> Option<ViewportFault> {
    ViewportFault::of_status(status)
}

/// The status unchanged; a refusal is said once for its cause.
#[inline(never)]
fn reported(status: i32, call: u32) -> i32 {
    if let Some(fault) = fault_of(status) {
        let mut said = SAID.get().get();
        let first = said.first(fault);
        SAID.get().set(said);
        // SAFETY: the UI task is the only caller, as for every `dlog::ev` of the package
        if first {
            unsafe {
                dlog::ev(
                    dkrt_sdk::logk::VIEWPORT_REFUSED,
                    dkrt_sdk::logk::F_ERROR,
                    [fault.cause(), call, 0, 0, 0],
                )
            };
        }
    }
    status
}

/// `dk_sample_viewport_init`.
///
/// # Safety
/// As `viewport_abi::init`.
pub unsafe extern "C" fn dk_sample_viewport_init(vp: *mut u8) -> i32 {
    reported(viewport_abi::init(vp), INIT)
}

/// `dk_sample_viewport_enter`.
///
/// # Safety
/// As `viewport_abi::enter`.
pub unsafe extern "C" fn dk_sample_viewport_enter(vp: *mut u8, input: *const u8) -> i32 {
    reported(viewport_abi::enter(vp, input), ENTER)
}

/// `dk_sample_viewport_loop`.
///
/// # Safety
/// As `viewport_abi::mark_loop`.
pub unsafe extern "C" fn dk_sample_viewport_loop(vp: *mut u8, frame: u32) -> i32 {
    reported(viewport_abi::mark_loop(vp, frame), LOOP)
}

/// `dk_sample_viewport_sync`.
///
/// # Safety
/// As `viewport_abi::sync`.
pub unsafe extern "C" fn dk_sample_viewport_sync(
    vp: *mut u8,
    input: *const u8,
    out: *mut u8,
) -> i32 {
    reported(viewport_abi::sync(vp, input, out), SYNC)
}

/// `dk_sample_viewport_zoom`.
///
/// # Safety
/// As `viewport_abi::zoom`.
pub unsafe extern "C" fn dk_sample_viewport_zoom(vp: *mut u8, delta: i32) -> i32 {
    reported(viewport_abi::zoom(vp, delta), ZOOM)
}

/// `dk_frame_window_frame_of_word`: no refusal to say.
pub extern "C" fn dk_frame_window_frame_of_word(frames: u32, word: u32) -> u32 {
    viewport_abi::frame_of_word(frames, word)
}

#[cfg(test)]
mod tests;
