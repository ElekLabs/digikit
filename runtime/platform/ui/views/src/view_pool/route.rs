//! `route`: core/input delivers a key event to the view that took the key's press.

use super::ViewPool;
use crate::logical_key::LogicalKey;
use crate::slot_cookie::SlotCookie;
use crate::view_slot::SlotState;
use dkrt_input_keys::KeyFlags;

impl ViewPool {
    /// An event of a key that the view `cookie` took, whatever view is on top. A cookie of a slot that is free or was reused is stale: the event is dropped with no call. Otherwise the module's `key` or
    /// `input` gets it (a release that an action of the press waits for is not given). The event is always consumed.
    pub fn route(&self, cookie: SlotCookie, code: u32, flags: KeyFlags) {
        let Some((_, defer)) = self.link() else {
            return;
        };
        let synthetic = flags.raw() & KeyFlags::synthetic_up().raw() != 0;
        let Some(slot) = cookie.slot() else {
            return;
        };
        let view = self.slot(slot);
        // stale: the slot is free, or the view of that cookie is gone and the slot was reused
        if matches!(view.state(), SlotState::Free | SlotState::Opening)
            || u32::from(view.count()) != cookie.count()
        {
            return;
        }
        // the release of a key whose press queued an action: this view takes it, whatever the module says, so no action that the press queued sees a second key event
        if !flags.is_press() && !synthetic && defer.released(code) {
            return;
        }
        // a closing view hears nothing but the synthetic up of its own close (`gone`)
        if (view.state() == SlotState::Closing && !synthetic)
            || !view.is_callable()
        {
            return;
        }
        let Some(key) = LogicalKey::of_code(code) else {
            return;
        };
        if synthetic {
            self.synthetic.set(self.synthetic.get().wrapping_add(1));
        }
        if flags.is_press() {
            defer.enter(code);
            self.call_key(view, key, flags);
            defer.leave();
        } else {
            self.call_key(view, key, flags);
        }
        if synthetic {
            self.synthetic.set(self.synthetic.get().wrapping_sub(1));
        }
    }
}
