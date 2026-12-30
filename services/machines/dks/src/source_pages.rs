//! The source view's page count set live over the firmware (finding 220): the firmware has one view for every track and builds its page vector once, so the count is written
//! from the machine type of the current track whenever the view paints, takes a key or asks for a knob's code. The rule is `SourcePages` of the owner crate; this file is the
//! firmware's side only: the view's fields, the capacity patch and the hook entries. Where the port has no capacity anchor (the device keeps a page count of its own in page
//! rows) nothing here runs.
use crate::native::{
    is_source_page, machine_type, track_machine, word, VIEW_PAGE, VIEW_PAGES_BEGIN, VIEW_PAGES_END,
    VIEW_SOUNDS,
};
use core::ptr::write_volatile;
use dkrt_svc_machines::machines::Machines;
use dkrt_svc_machines::native_page::source_knob::{SourceKnob, SourceView};
use dkrt_svc_machines::native_page::source_pages::{PageCursor, SourcePages};
use dkrt_svc_machines::native_page::track_machine::TrackMachine;
use dkrt_svc_rt::ImportCore;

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

/// The firmware view as the knob hooks read it.
struct FwView(*const u8);
impl SourceView for FwView {
    fn served(&self) -> bool {
        // SAFETY: made only from the view a hook was called with
        live() && unsafe { is_source_page(self.0) }
    }
    fn page(&self) -> u32 {
        unsafe { word(self.0, VIEW_PAGE) }
    }
    fn machine(&self) -> TrackMachine {
        unsafe { track_machine(self.0) }
    }
    fn track_type(&self, track: u32) -> i32 {
        unsafe { track_type(word(self.0, VIEW_SOUNDS), track) }
    }
}

/// The code the page `page` of type `ty` has for knob `knob`, from the owner's page table.
fn page_code(ty: i32, page: u32, knob: u32) -> Option<i32> {
    crate::DK_SVC_OWNER
        .with(|m| SourcePages::new(m.pages()).code(ty, page, knob))
        .flatten()
}

/// The code of knob `knob` of the source view (`mf_code_hook`): `SourceKnob::code`.
///
/// # Safety
/// `view` is the firmware view the hook was called with, on the UI task.
pub unsafe fn code(view: *const u8, knob: u32) -> i32 {
    sync(view);
    SourceKnob::code(&FwView(view), |ty, page| page_code(ty, page, knob))
}

/// The code of knob `knob` for the multi-track edit of track `track` (`mf_multi_hook`): `SourceKnob::multi_code`. The firmware's multi-track loop (FUN_4003b016, `tst`/`beq` at 0x4003b0ee after its slot-28 call) skips a track whose code is 0; -1 resumes the stock lookup.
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
    SourceKnob::multi_code(&ImportCore, &FwView(view), track, |ty, page| {
        page_code(ty, page, knob)
    })
}
