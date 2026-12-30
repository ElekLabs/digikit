//! `gone`: the firmware removed a view; the order of docs/plans/shortcuts.md 8.5a.

use super::ViewPool;
use crate::slot_cookie::SlotCookie;
use crate::slot_index::SlotIndex;
use crate::view_slot::SlotState;
use dkrt_sdk::logk;

impl ViewPool {
    /// The view of `slot` left the stack. The keys the view still holds get a synthetic up while the slot is still its own; then the slot is free and `closed` of the desc runs (unless the owner is gone).
    pub fn gone(&self, slot: u32) {
        let Some((fw, _)) = self.link() else {
            return;
        };
        let Some(slot) = SlotIndex::from_number(slot) else {
            return;
        };
        let view = self.slot(slot);
        if view.is_free() {
            return;
        }
        let desc = view.desc();
        let owner = view.owner(); // the slot is free (and has no owner) when `closed` runs
        fw.emit(
            u32::from(logk::VIEW_CLOSED),
            u32::from(logk::F_KEEP),
            view.owner(),
            slot.number(),
            0,
        );
        // 1. closing: a close from inside `key` is a no-op and the slot cannot be taken
        view.set_state(SlotState::Closing);
        // 2. the keys the view still holds get a synthetic up, with the desc intact; core/input leaves them orphans (the real up is consumed there)
        fw.key_unwind(SlotCookie::new(slot, view.count()).view_cookie(), true);
        // 3. free before `closed`: it may open a view and get this slot
        view.release();
        desc.call_closed(fw, owner);
    }
}
