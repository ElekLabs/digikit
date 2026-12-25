//! The firmware's top view, as a service file reads it.

#[cfg(target_arch = "m68k")]
extern "C" {
    fn dk_debug_top_view(out: *mut u32) -> i32;
}

/// The view on top of the firmware's view stack, or 0: an empty stack, data that is not ready, a firmware with no bound view stack, or a host build. UI task only.
pub fn top_view() -> usize {
    #[cfg(target_arch = "m68k")]
    {
        let mut out = [0u32; 2];
        // SAFETY: the UI task calls it; `out` holds the two words
        if unsafe { dk_debug_top_view(out.as_mut_ptr()) } == 0 {
            return out[0] as usize;
        }
    }
    0
}
