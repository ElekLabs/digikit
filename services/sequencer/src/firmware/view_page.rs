//! `ViewPage`: the page of 16 steps the firmware's trig keys show, the one value of the project's settings that the PAGE and arrow keys move (finding 212).
//!
//! The crate is neutral: it names no address. The service file implements the trait over the port's functions (`dks/src/firmware/view_page.rs`) and the crate's tests over a cell. It is one value for every
//! track, kept in the project settings (not in a view), and read in the UI task.
use dkrt_abi::provider::Status;

pub trait ViewPage {
    /// The page, from 0: the trig keys show steps `16 * page` to `16 * page + 15`. `E_BUSY` when there is no project yet, `E_NOT_FOUND` when the device's port has no such value.
    fn page() -> Result<u32, Status>;
}

/// A page a test sets per thread: no firmware, no shared state between tests.
#[cfg(test)]
pub(crate) mod fake {
    use super::ViewPage;
    use core::cell::Cell;
    use dkrt_abi::provider::Status;
    use dkrt_sdk::{E_BUSY, E_NOT_FOUND};

    std::thread_local! {
        static PAGE: Cell<Option<u32>> = const { Cell::new(None) };
        static ABSENT: Cell<bool> = const { Cell::new(false) };
    }

    pub(crate) struct FakeViewPage;

    impl FakeViewPage {
        pub(crate) fn set(page: u32) {
            PAGE.with(|p| p.set(Some(page)));
        }

        /// A port without the value.
        pub(crate) fn absent(absent: bool) {
            ABSENT.with(|a| a.set(absent));
        }

        /// No project yet.
        pub(crate) fn clear() {
            PAGE.with(|p| p.set(None));
        }
    }

    impl ViewPage for FakeViewPage {
        fn page() -> Result<u32, Status> {
            if ABSENT.with(Cell::get) {
                return Err(E_NOT_FOUND);
            }
            PAGE.with(Cell::get).ok_or(E_BUSY)
        }
    }
}
