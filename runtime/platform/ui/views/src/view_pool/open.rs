//! `open`: a module's view gets a slot and is pushed, or pushed at the key release.

use super::ViewPool;
use crate::open_error::OpenError;
use crate::slot_index::SlotIndex;
use crate::view_desc::ViewDesc;
use crate::view_firmware::ViewFirmware;
use crate::view_handle::ViewHandle;
use crate::view_slot::SlotState;
use core::ffi::c_void;
use dkrt_sdk::logk;

impl ViewPool {
    /// Opens a view for `owner`, or gives the one it has open with the same `id` (a view that is closing does not count). In a key callback (a press) the view is pushed when the key is released: the handle is valid at once (`closed` runs if the push then fails, or if the handle is closed
    /// before the push) and the slot is taken. Refused (`OpenError`) when the desc is wrong (no `id`, no draw, unknown flags, a `tick` with no period), a synthetic up is being delivered, no slot is free, the poll cannot start or the
    /// firmware could not make the view.
    pub fn open(&self, owner: usize, desc: ViewDesc) -> Result<ViewHandle, OpenError> {
        let (fw, defer) = self.link().ok_or(OpenError::Push)?;
        desc.check()?;
        if let Some(open) = self.find(owner, &desc) {
            return Ok(open);
        }
        if self.synthetic.get() != 0 {
            return Err(OpenError::Context); // a key callback that gets the synthetic up of a closing view opens nothing
        }
        let slot = SlotIndex::ALL
            .into_iter()
            .find(|&slot| self.slot(slot).is_free())
            .ok_or(OpenError::Busy)?;
        let started = fw.poll_start();
        if started != 0 {
            return Err(OpenError::Poll(started));
        }
        // the slot is taken before the push: the firmware may call back into it as soon as the view is on the stack
        let view = self.slot(slot);
        view.take(owner, desc);
        if defer.active() {
            // a key callback on a press: the push waits for the release, which our view of the key takes
            if defer.add(owner, push_deferred, self.ctx(), slot.number()) != 0 {
                view.release_unpushed();
                return Err(OpenError::Push);
            }
            return Ok(ViewHandle::new(view.count(), slot));
        }
        if !self.push_slot(fw, slot) {
            return Err(OpenError::Push);
        }
        Ok(ViewHandle::new(view.count(), slot))
    }

    /// The view `owner` has open (or about to open) with the `id` of `desc`.
    pub(super) fn find(&self, owner: usize, desc: &ViewDesc) -> Option<ViewHandle> {
        SlotIndex::ALL.into_iter().find_map(|slot| {
            let view = self.slot(slot);
            let live = matches!(view.state(), SlotState::Opening | SlotState::Open);
            (live && view.owner() == owner && view.desc().same_id(desc))
                .then(|| ViewHandle::new(view.count(), slot))
        })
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
