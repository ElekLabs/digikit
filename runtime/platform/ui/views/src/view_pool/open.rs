//! `open`: a module's view gets a slot and is pushed, or pushed at the key release.

use super::ViewPool;
use crate::slot_index::SlotIndex;
use crate::view_desc::ViewDesc;
use crate::view_firmware::ViewFirmware;
use crate::view_handle::ViewHandle;
use crate::view_slot::SlotState;
use core::ffi::c_void;
use dkrt_sdk::logk;

impl ViewPool {
    /// Opens a view for `owner`. In a key callback (a press) the view is pushed when the key is released: the handle is valid at once (`closed` runs if the push then fails, or if the handle is closed
    /// before the push) and the slot is taken. `None` when the desc is wrong (none, no draw, unknown flags), a synthetic up is being delivered, no slot is free, the poll cannot start or the
    /// firmware could not make the view.
    pub fn open(&self, owner: usize, desc: Option<ViewDesc>) -> Option<ViewHandle> {
        let (fw, defer) = self.link()?;
        let desc = desc.filter(ViewDesc::is_valid)?;
        if self.synthetic.get() != 0 {
            return None; // a key callback that gets the synthetic up of a closing view opens nothing
        }
        let slot = SlotIndex::ALL
            .into_iter()
            .find(|&slot| self.slot(slot).is_free())?;
        if fw.poll_start() != 0 {
            return None;
        }
        // the slot is taken before the push: the firmware may call back into it as soon as the view is on the stack
        let view = self.slot(slot);
        view.take(owner, desc);
        if defer.active() {
            // a key callback on a press: the push waits for the release, which our view of the key takes
            if defer.add(owner, push_deferred, self.ctx(), slot.number()) != 0 {
                view.release_unpushed();
                return None;
            }
            return Some(ViewHandle::new(view.count(), slot));
        }
        if !self.push_slot(fw, slot) {
            return None;
        }
        Some(ViewHandle::new(view.count(), slot))
    }

    /// The firmware view of `slot` is made and pushed. False when it could not be made: the slot is free again.
    fn push_slot(&self, fw: &ViewFirmware, slot: SlotIndex) -> bool {
        let view = self.slot(slot);
        let made = fw.push(slot.number(), view.is_overlay());
        view.set_fw_view(made);
        if made == 0 {
            view.release_unpushed();
            return false;
        }
        view.set_state(SlotState::Open);
        fw.emit(
            u32::from(logk::VIEW_OPENED),
            u32::from(logk::F_KEEP),
            view.owner(),
            view.flags(),
            slot.number(),
        );
        true
    }
}

/// The deferred push of the view in `slot`; `ctx` is the pool that queued it.
pub(super) unsafe extern "C" fn push_deferred(ctx: *mut c_void, slot: u32) {
    // SAFETY: `open` queued this action with the pool itself as `ctx`, and the pool outlives its queued actions.
    let pool = unsafe { &*ctx.cast::<ViewPool>() };
    let Some((fw, _)) = pool.link() else {
        return;
    };
    let Some(slot) = SlotIndex::from_number(slot) else {
        return;
    };
    let view = pool.slot(slot);
    let desc = view.desc();
    if view.state() != SlotState::Opening {
        return;
    }
    if !pool.push_slot(fw, slot) {
        desc.call_closed(fw, view.owner()); // the caller has the handle: it learns that the view did not come
    }
}
