//! `set_chords`: the focused component of a view tells the pool which chords it acts on.

use super::ViewPool;
use crate::chord_list::ChordList;
use crate::view_handle::ViewHandle;
use crate::view_slot::SlotState;
use dkrt_sdk::E_NOT_FOUND;

impl ViewPool {
    /// Keeps the list `count` chords at `chords` (static: the pool keeps the pointer) for the view `handle`, and whether the view is `modal`: while it is, no view or global shortcut fires. The list
    /// replaces the earlier one, so a view says it again whenever its focus changes; a closed view has none. Refused with the status (`E_NOT_FOUND` for a handle that is no open view, `E_CONTRACT` for a null list
    /// with a count, an odd pointer or too long a list); the view keeps the list it had.
    pub fn set_chords(
        &self,
        handle: ViewHandle,
        chords: *const u8,
        count: u32,
        modal: u32,
    ) -> Result<(), i32> {
        let (_, view) = self.view_of(handle).ok_or(E_NOT_FOUND)?;
        if !matches!(view.state(), SlotState::Opening | SlotState::Open) {
            return Err(E_NOT_FOUND);
        }
        view.set_chords(ChordList::read(chords, count, modal)?);
        Ok(())
    }

    /// The owner of the view `handle` names, or 0 for a handle that is no live view: for the log of a refusal.
    pub fn owner_of(&self, handle: ViewHandle) -> usize {
        self.view_of(handle).map_or(0, |(_, view)| view.owner())
    }
}
