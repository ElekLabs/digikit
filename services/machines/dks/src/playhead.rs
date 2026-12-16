//! The playhead follower of the visible native page over the firmware (`native_page::follow` holds the rules): the runtime's `dk_playhead_*` imports are the voice, the top view of
//! the firmware's view stack and the page table are the screen. One UI task draws and ticks, so the follower is a static, as the clipped bitmap of `native.rs` is. A host build has no
//! runtime and no view: the effects do nothing.
use dkrt_svc_machines::native_page::{Follow, Screen, Voice};

#[cfg(target_arch = "m68k")]
extern "C" {
    fn dk_playhead_select(track: i32);
    fn dk_playhead_position(track: u32, frame: *mut u32) -> i32;
    fn dk_debug_top_view(out: *mut u32) -> i32;
}

struct RuntimeVoice;
impl Voice for RuntimeVoice {
    fn select(&mut self, _track: u32) {
        #[cfg(target_arch = "m68k")]
        // SAFETY: the UI task calls it (<dk/platform/playhead.h>)
        unsafe {
            dk_playhead_select(_track as i32)
        }
    }
    fn clear(&mut self) {
        #[cfg(target_arch = "m68k")]
        // SAFETY: as `select`
        unsafe {
            dk_playhead_select(-1)
        }
    }
    fn sounding(&mut self, _track: u32) -> bool {
        #[cfg(target_arch = "m68k")]
        // SAFETY: as `select`; the frame is not wanted
        unsafe {
            dk_playhead_position(_track, core::ptr::null_mut()) == 1
        }
        #[cfg(not(target_arch = "m68k"))]
        false
    }
}

struct FwScreen;
impl FwScreen {
    /// Is `view` the firmware's top view? A read that cannot say (no stack, data not ready) is a no: the follower stops and the next draw selects again.
    fn on_top(_view: usize) -> bool {
        #[cfg(target_arch = "m68k")]
        {
            let mut out = [0u32; 2];
            // SAFETY: the UI task calls it; `out` holds the two words
            unsafe { dk_debug_top_view(out.as_mut_ptr()) == 0 && out[0] as usize == _view }
        }
        #[cfg(not(target_arch = "m68k"))]
        false
    }
}
impl Screen for FwScreen {
    fn asking(&mut self, view: usize) -> Option<u32> {
        if !Self::on_top(view) {
            return None;
        }
        crate::native::asked_track(view as *const u8)
    }
    fn invalidate(&mut self, view: usize) {
        // SAFETY: the view was the top view of the stack a moment ago (`asking`)
        unsafe { crate::native::invalidate(view as *const u8) }
    }
}

static mut FOLLOW: Follow = Follow::new();

fn follow() -> &'static mut Follow {
    // SAFETY: the UI task is the only caller
    unsafe { &mut *core::ptr::addr_of_mut!(FOLLOW) }
}

/// The draw hook drew machine page `view`; `asks` is the track when the page asks for the position.
pub fn drawn(view: usize, asks: Option<u32>) {
    follow().drawn(view, asks, &mut RuntimeVoice);
}

/// One pass of the service tick at block clock `blocks`.
pub fn tick(blocks: u32) {
    follow().tick(blocks, &mut RuntimeVoice, &mut FwScreen);
}

/// The service goes: nothing is published.
pub fn stop() {
    follow().stop(&mut RuntimeVoice);
}
