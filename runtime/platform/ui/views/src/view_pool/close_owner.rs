//! `close_owner`: a module unloads.

use super::open::push_deferred;
use super::ViewPool;
use crate::slot_cookie::SlotCookie;
use crate::slot_index::SlotIndex;
use crate::view_slot::SlotState;

impl ViewPool {
    /// The owner unloads: closes each of its views and calls nothing of its desc any more (not draw, key or closed). Returns how many were closed.
    pub fn close_owner(&self, owner: usize) -> u32 {
        let Some((fw, defer)) = self.link() else {
            return 0;
        };
        let mut closed = 0;
        for slot in SlotIndex::ALL {
            let view = self.slot(slot);
            if view.is_free() || view.owner() != owner {
                continue;
            }
            view.drop_callbacks(); // nothing of the desc is called any more
                                   // its keys are orphans: no code of the module runs for them
            fw.key_unwind(SlotCookie::new(slot, view.count()).view_cookie(), false);
            match view.state() {
                SlotState::Opening => {
                    // its push has not happened: nothing is on the stack, the slot is free
                    defer.cancel(push_deferred, self.ctx(), slot.number());
                    view.abandon();
                }
                SlotState::Open => {
                    Self::request_close(fw, view);
                    closed += 1;
                }
                SlotState::Free | SlotState::Closing => {}
            }
        }
        closed
    }
}
