//! The source view's page count set live over the firmware (finding 220): the firmware has one view for every track and builds its page vector once, so the count is written
//! from the machine type of the current track whenever the view paints, takes a key or asks for a knob's code. The rule is `SourcePages` of the owner crate; this file is the
//! firmware's side only: the view's fields, the capacity patch and the hook entries. Where the port has no capacity anchor (the device keeps a page count of its own in page
//! rows) nothing here runs.
use crate::native::{
    is_source_page, machine_type, word, VIEW_PAGE, VIEW_PAGES_BEGIN, VIEW_PAGES_END, VIEW_SOUNDS,
};
use core::ptr::write_volatile;
use dkrt_svc_machines::machines::Machines;
use dkrt_svc_machines::source_pages::{PageCursor, SourcePages};

/// Does this firmware have the live count? The port binds the capacity anchor (`cf.page.site.source_pages.capacity`) only where the view's page vector is built once for every track.
#[cfg(target_arch = "m68k")]
pub fn live() -> bool {
    core::hint::black_box(
        dkrt_abi::dev_addr::DevAddr::of_static(core::ptr::addr_of!(
            dkfw::page::SOURCE_PAGES_CAPACITY
        ))
        .get(),
    ) != 0
}
#[cfg(not(target_arch = "m68k"))]
pub fn live() -> bool {
    false
}

/// The machine type of `track` (`cf.project.fn.track_type` over the view's sounds), -1 without one. Called only where `live()` holds: the port that binds the capacity anchor
/// binds this function too (Syntakt 1.42), so the call needs no guard; a port that bound the one and not the other would not load the service file.
#[cfg(target_arch = "m68k")]
unsafe fn track_type(sounds: u32, track: u32) -> i32 {
    dkfw::project::track_type(sounds, track as i32)
}
#[cfg(not(target_arch = "m68k"))]
unsafe fn track_type(_: u32, _: u32) -> i32 {
    -1
}

/// The value of the capacity patch: the most pages the view can show.
pub fn capacity(_: &Machines) -> u32 {
    SourcePages::CAPACITY
}

/// The firmware view's page vector and current page.
struct FwCursor(*const u8);
impl FwCursor {
    unsafe fn put(&self, off: usize, value: u32) {
        write_volatile(self.0.add(off) as *mut u32, value);
    }
}
impl PageCursor for FwCursor {
    fn index(&self) -> u32 {
        unsafe { word(self.0, VIEW_PAGE) }
    }
    fn set_index(&self, index: u32) {
        unsafe { self.put(VIEW_PAGE, index) }
    }
    fn count(&self) -> u32 {
        unsafe { word(self.0, VIEW_PAGES_END).wrapping_sub(word(self.0, VIEW_PAGES_BEGIN)) / 4 }
    }
    fn set_count(&self, count: u32) {
        unsafe {
            self.put(
                VIEW_PAGES_END,
                word(self.0, VIEW_PAGES_BEGIN).wrapping_add(4 * count),
            )
        }
    }
}

/// Makes the source view show the pages of the current track's machine type. A view that is not the source page, or a firmware without the live count, is left alone.
///
/// # Safety
/// `view` is the firmware view the hook was called with, on the UI task.
pub unsafe fn sync(view: *const u8) {
    if !live() || !is_source_page(view) {
        return;
    }
    let ty = machine_type(view);
    crate::DK_SVC_OWNER.with(|m| SourcePages::new(m.pages()).sync(ty, &FwCursor(view)));
}

/// The code of knob `knob` of the source view (`mf_code_hook`): the page's own code after the first page, -1 (the stock mapper) on the first page, on a type without the page and on
/// a view that is not the source page.
///
/// # Safety
/// `view` is the firmware view the hook was called with, on the UI task.
pub unsafe fn code(view: *const u8, knob: u32) -> i32 {
    if !is_source_page(view) {
        return -1;
    }
    sync(view);
    let ty = machine_type(view);
    let page = word(view, VIEW_PAGE);
    crate::DK_SVC_OWNER
        .with(|m| SourcePages::new(m.pages()).code(ty, page, knob))
        .flatten()
        .unwrap_or(-1)
}

/// The code of knob `knob` for the multi-track edit of track `track` (`mf_multi_hook`): -1 resumes the stock lookup (a view that is not the source page, or a first page the track's type has no overlay for). On a
/// later page the track gets that page's code of its own machine type; a track whose type has no such page gets `SourcePages::SKIP` (0): the firmware's multi-track loop (FUN_4003b016, `tst`/`beq` at 0x4003b0ee after its slot-28 call) skips a track whose code is 0.
///
/// # Safety
/// `view` is the firmware view the hook was called with, on the UI task.
#[no_mangle]
pub unsafe extern "C" fn dks_multi_code(
    view: *const u8,
    track: u32,
    _first: u32,
    knob: u32,
) -> i32 {
    if !live() || !is_source_page(view) {
        return -1;
    }
    let page = word(view, VIEW_PAGE);
    let ty = track_type(word(view, VIEW_SOUNDS), track);
    if page == 0 {
        // the first page: a track whose module declares an overlay page 0 takes its bindings, any other track resumes the stock lookup
        return crate::DK_SVC_OWNER
            .with(|m| SourcePages::new(m.pages()).code(ty, 0, knob))
            .flatten()
            .unwrap_or(-1);
    }
    crate::DK_SVC_OWNER
        .with(|m| SourcePages::new(m.pages()).multi_code(ty, page, knob))
        .unwrap_or(SourcePages::SKIP)
}
