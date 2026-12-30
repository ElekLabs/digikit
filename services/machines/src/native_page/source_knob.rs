//! Which parameter code a knob of the source view has, for the view's own track and for each further track of a multi-track edit. The hooks of the service file only
//! read the firmware (through [`SourceView`]) and the page table; what a knob gets is decided here, so the rules have host tests over a fake view.
use crate::native_page::track_machine::TrackMachine;
use dkrt_abi::core_api::CoreApi;

/// What the knob hooks read from the firmware's view.
pub trait SourceView {
    /// Is it the SRC page of a view with the live page count?
    fn served(&self) -> bool;
    /// The current page.
    fn page(&self) -> u32;
    /// The machine of the view's own sound.
    fn machine(&self) -> TrackMachine;
    /// The machine type of `track` (-1: none).
    fn track_type(&self, track: u32) -> i32;
}

/// A knob of the source view. `page_code(ty, page)` is the code that page of type `ty` has for it ([`SourcePages::code`](crate::native_page::source_pages::SourcePages::code)).
pub struct SourceKnob;

impl SourceKnob {
    /// The code for the view's own track; [`TrackMachine::STOCK`] on a view that is not served.
    pub fn code(view: &impl SourceView, page_code: impl FnOnce(i32, u32) -> Option<i32>) -> i32 {
        if !view.served() {
            return TrackMachine::STOCK;
        }
        let page = view.page();
        view.machine().knob_code(|ty| page_code(ty, page))
    }

    /// The code for `track`, one more track of a multi-track edit, judged by its own machine; [`TrackMachine::STOCK`] on a view that is not served.
    pub fn multi_code<C: CoreApi>(
        core: &C,
        view: &impl SourceView,
        track: u32,
        page_code: impl FnOnce(i32, u32) -> Option<i32>,
    ) -> i32 {
        if !view.served() {
            return TrackMachine::STOCK;
        }
        let page = view.page();
        TrackMachine::of(core, track, view.track_type(track))
            .multi_code(page, |ty| page_code(ty, page))
    }
}

#[cfg(test)]
mod tests;
