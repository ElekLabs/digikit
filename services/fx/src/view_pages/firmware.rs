//! The calls into the service file (`dks/src/views.rs`), which holds what is the firmware's: the port's addresses, the view layout and the stock functions. A host build has none.
use super::{Firmware, ViewCalls, ViewFacts};
use crate::page_plan::EffectView;

#[cfg(target_arch = "m68k")]
extern "C" {
    fn dk_fx_view_facts(facts: *mut ViewFacts);
    fn dk_fx_view_alloc(bytes: u32) -> u32;
    fn dk_fx_view_set_page(master: bool, view: u32, index: u32);
    fn dk_fx_view_invalidate(view: u32);
}

impl ViewFacts {
    /// The facts of the port the file runs on.
    pub fn of_port() -> ViewFacts {
        #[allow(unused_mut)]
        let mut facts = ViewFacts::default();
        // SAFETY: the file writes one `ViewFacts`
        #[cfg(target_arch = "m68k")]
        unsafe {
            dk_fx_view_facts(&mut facts)
        };
        facts
    }
}

#[cfg(target_arch = "m68k")]
impl ViewCalls for Firmware {
    fn alloc(&mut self, bytes: u32) -> u32 {
        // SAFETY: the UI task runs it (all three calls)
        unsafe { dk_fx_view_alloc(bytes) }
    }
    fn set_page(&mut self, kind: EffectView, view: u32, index: u32) {
        unsafe { dk_fx_view_set_page(kind == EffectView::Master, view, index) }
    }
    fn invalidate(&mut self, view: u32) {
        unsafe { dk_fx_view_invalidate(view) }
    }
}

#[cfg(not(target_arch = "m68k"))]
impl ViewCalls for Firmware {
    fn alloc(&mut self, _bytes: u32) -> u32 {
        0
    }
    fn set_page(&mut self, _kind: EffectView, _view: u32, _index: u32) {}
    fn invalidate(&mut self, _view: u32) {}
}
