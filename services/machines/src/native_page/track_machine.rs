//! The machine of a track as the source view and the multi-track edit may use it. A track that can hold none of our machines (`machine_tracks`: the analog tracks of the
//! Syntakt) is barred when it holds one of our types all the same: it gets no page and no code of ours, and no code of the stock code either, whose machine row for that
//! type names our parameters. A stock type is usable on every track.
use crate::native_page::source_pages::SourcePages;
use dkrt_abi::core_api::CoreApi;

/// A track's machine type, or the refusal of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackMachine {
    /// The type the pages are looked up by (-1: none).
    Usable(i32),
    /// One of our types on a track that can hold none.
    Barred,
}

impl TrackMachine {
    /// The knob code that resumes the stock lookup.
    pub const STOCK: i32 = -1;

    /// The machine of `track` of the device `core` runs on, which holds type `ty`.
    pub fn of<C: CoreApi>(core: &C, track: u32, ty: i32) -> TrackMachine {
        let ours =
            u32::try_from(ty).is_ok_and(|t| crate::profile(core).is_some_and(|p| p.is_dyn_type(t)));
        if ours && !crate::device::machine_tracks::holds(core, track) {
            TrackMachine::Barred
        } else {
            TrackMachine::Usable(ty)
        }
    }

    /// The type the pages of the view go by: a barred track has none.
    pub fn ty(self) -> i32 {
        match self {
            TrackMachine::Usable(ty) => ty,
            TrackMachine::Barred => -1,
        }
    }

    /// The code of a knob of the view. `page_code` is the code the type's page has for it (`SourcePages::code`), `None` without one: the stock mapper then. A barred
    /// track has no parameter under the knob ([`SourcePages::SKIP`]; the firmware's turn returns at once on that code).
    pub fn knob_code(self, page_code: impl FnOnce(i32) -> Option<i32>) -> i32 {
        match self {
            TrackMachine::Usable(ty) => page_code(ty).unwrap_or(Self::STOCK),
            TrackMachine::Barred => SourcePages::SKIP,
        }
    }

    /// The code of a knob on page `page` for one more selected track of a multi-track edit. On the first page a track without a page code of its own resumes the stock
    /// lookup; on a later page it is skipped, so the edit never writes another page's parameter. A barred track is skipped on every page.
    pub fn multi_code(self, page: u32, page_code: impl FnOnce(i32) -> Option<i32>) -> i32 {
        match self {
            TrackMachine::Usable(ty) => page_code(ty).unwrap_or(if page == 0 {
                Self::STOCK
            } else {
                SourcePages::SKIP
            }),
            TrackMachine::Barred => SourcePages::SKIP,
        }
    }
}

#[cfg(test)]
mod tests;
