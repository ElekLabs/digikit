//! `close`: the module asks for the close of its view.

use super::open::push_deferred;
use super::ViewPool;
use crate::slot_cookie::SlotCookie;
use crate::view_firmware::ViewFirmware;
use crate::view_handle::ViewHandle;
use crate::view_slot::{SlotState, ViewSlot};
use core::ffi::c_void;

impl ViewPool {
    /// Asks for the close of an open view; in a key callback (a press) it happens when the key is released. No effect on a handle that is closed or not valid. `closed` of the desc runs later, from `gone`.
    pub fn close(&self, handle: ViewHandle) {
        let Some((fw, defer)) = self.link() else {
            return;
        };
        let Some((slot, view)) = self.view_of(handle) else {
            return;
        };
        if view.state() == SlotState::Opening {
            // closed before the push: it never reached the stack, the module still hears `closed`
            let desc = view.desc();
            let owner = view.owner();
            defer.cancel(push_deferred, self.ctx(), slot.number());
            view.abandon();
            desc.call_closed(fw, owner);
            return;
        }
        if view.state() != SlotState::Open {
            return;
        }
        let cookie = SlotCookie::new(slot, view.count());
        if defer.active() && defer.add(view.owner(), close_deferred, self.ctx(), cookie.raw()) == 0
        {
            return; // the view stays until the key is released and takes the release itself
        }
        Self::request_close(fw, view);
    }

    /// The view is CLOSING and the firmware is asked to flag it for removal.
    pub(super) fn request_close(fw: &ViewFirmware, view: &ViewSlot) {
        view.set_state(SlotState::Closing);
        fw.close(view.fw_view());
    }
}

/// The deferred close; `arg` is the cookie of the view (the slot, and the reuse count of the slot above it), so that a close for a view that is gone does not reach the next view in its slot.
unsafe extern "C" fn close_deferred(ctx: *mut c_void, arg: u32) {
    // SAFETY: `close` queued this action with the pool itself as `ctx`, and the pool outlives its queued actions.
    let pool = unsafe { &*ctx.cast::<ViewPool>() };
    let Some((fw, _)) = pool.link() else {
        return;
    };
    let cookie = SlotCookie::from_raw(arg);
    let Some(slot) = cookie.slot() else {
        return;
    };
    let view = pool.slot(slot);
    if view.state() == SlotState::Open && u32::from(view.count()) == cookie.count() {
        ViewPool::request_close(fw, view);
    }
}
