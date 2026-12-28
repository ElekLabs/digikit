//! `dk_shortcuts_list`: a window of the list of actions, into the caller's array.
use super::listing::Listing;
use super::{on_ui_task, sized, Entry};
use crate::shortcuts::Shortcuts;
use crate::subscription::KeyRoutine;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::Status;

impl<R: KeyRoutine> Shortcuts<R> {
    /// Write the listed actions from the `first`th on to `out`, at most `max`: how many were written (fewer than `max` at the end). The first entry's `size` says the caller's struct.
    ///
    /// # Safety
    /// `out` is null or has room for `max` entries of the size its first one gives (it may be unaligned).
    pub unsafe fn list_into<C: CoreApi>(
        &self,
        core: &C,
        first: u32,
        out: *mut Entry,
        max: u32,
    ) -> Result<usize, Status> {
        on_ui_task(core)?;
        if max == 0 {
            return Err(dkrt_sdk::E_RANGE);
        }
        sized(out)?;
        let listing = Listing::of(core, self);
        let rows = listing
            .rows()
            .iter()
            .skip(first as usize)
            .take(max as usize);
        let mut n = 0;
        for row in rows {
            out.add(n).write_unaligned(Entry::of(core, row));
            n += 1;
        }
        Ok(n)
    }
}
