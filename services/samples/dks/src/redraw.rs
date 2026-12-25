//! The tick of the file (the UI task, once a pass; `tick =` of `service!`): a page that waits for sample data is drawn again when the data is there, at most four times a second
//! (`redraws.rs` of the service).
use crate::DK_SVC_OWNER;
use dkrt_svc_rt::ImportCore;

/// The tick over any way to draw again (a host test counts the calls: a host image has no view to draw). The owner only says whether a redraw is due; the draw is asked for
/// outside it, so what the firmware does with the call never meets a busy owner. Before `init` and after `fini` there is none.
pub fn tick_with(blocks: u32, redraw: impl FnOnce()) {
    if DK_SVC_OWNER.with(|s| s.take_redraw(&ImportCore, blocks)) == Some(true) {
        redraw();
    }
}

/// # Safety
/// The runtime calls it in the UI task.
pub unsafe extern "C" fn tick(_ctx: *mut u8) {
    tick_with(dkrt_svc_rt::blocks(), draw_again);
}

/// Has the firmware draw its views again: the top view is marked, and the render draws from the topmost opaque view up, so the page is drawn whichever view of the screen is its own.
/// With no top view (and on a host) nothing happens.
fn draw_again() {
    #[cfg(target_arch = "m68k")]
    {
        let view = dkrt_svc_rt::top_view();
        if view != 0 {
            // SAFETY: the top view of the stack, read just now, on the UI task
            unsafe { dkfw::view::invalidate(view as *mut u8) }
        }
    }
}
